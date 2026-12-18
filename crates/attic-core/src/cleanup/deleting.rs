//! Deleting a path for good: the one place attic does it, behind the checks
//! that keep it from reaching anything it was not asked to.

use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

use crate::inventory::{Store, scan_subtree};
use crate::kernel::{AtticError, Config, Level, Result, human, record_system};
use crate::suggestions::{Warning, is_protected};

/// Where a path is, for the checks that depend on it.
#[derive(Debug, Clone, Copy)]
pub struct Scope<'a> {
    /// The home folder.
    pub home: &'a Path,
    /// The folders attic scans.
    pub roots: &'a [PathBuf],
}

/// Why a path may not be deleted for good.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// A root, the home folder or a standard home folder.
    Protected,
    /// A macOS system folder, an Applications folder, or what is inside one.
    SystemPath,
    /// Not under any folder attic scans.
    OutsideRoots,
    /// attic has no row for it, so it never showed it to the person.
    NotListed,
    /// The path itself is a symlink.
    Symlink,
    /// The git probe found unsaved work in it.
    UnsavedWork,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Refusal::Protected => "it is a top-level folder",
            Refusal::SystemPath => "it is a system or applications path",
            Refusal::OutsideRoots => "it is outside the folders attic has scanned",
            Refusal::NotListed => "attic does not list it",
            Refusal::Symlink => "it is a symlink",
            Refusal::UnsavedWork => "it holds unsaved git work",
        })
    }
}

/// The deletions ledger is rotated once it holds this many bytes: about five
/// thousand deletes.
pub const LEDGER_MAX_BYTES: u64 = 1024 * 1024;

/// What [`delete_permanently`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteOutcome {
    /// Gone for good.
    Deleted {
        /// The size it had in the store.
        bytes: u64,
        /// The files it held (1 for a file).
        files: u64,
    },
    /// The watcher asked to stop. What was reached is gone, the rest is still
    /// there, and the store has been brought in line with the disk.
    Stopped {
        /// The files removed before it stopped.
        removed: u64,
        /// The files the store said it held.
        of: u64,
    },
    /// It was no longer there; its rows were dropped.
    AlreadyGone {
        /// The size it had in the store.
        bytes: u64,
    },
}

/// How far a delete has got, handed to the watcher every few dozen removals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeleteProgress {
    /// The files removed so far.
    pub files: u64,
}

/// Where the record of a delete goes, and the time it carries.
#[derive(Debug, Clone, Copy)]
pub struct Ledger<'a> {
    /// The ledger file.
    pub path: &'a Path,
    /// The unix time written on its lines.
    pub now: i64,
}

/// How many removals pass between two calls to the watcher.
const WATCH_EVERY: u64 = 64;

/// macOS's own folders, the shared Library and the Applications folder: these
/// and everything inside them are never deleted for good.
const SYSTEM_TREES: [&str; 9] = [
    "/System",
    "/usr",
    "/bin",
    "/sbin",
    "/private",
    "/Library",
    "/cores",
    "/Applications",
    "/opt",
];

/// Folders that hold other people's homes and disks: the folder itself is
/// protected, not what is inside it.
const SYSTEM_FOLDERS: [&str; 2] = ["/Users", "/Volumes"];

/// Whether `path` is a system or applications path. The home folder's own
/// `Applications` counts too. Anything else under `home` does not: a home
/// folder can sit under `/private` (a temp folder, a volume), and what is in
/// it is the person's. The comparison ignores case, as the default macOS
/// volume does.
fn is_system_path(path: &Path, home: &Path) -> bool {
    if starts_with_ignoring_case(path, &home.join("Applications")) {
        return true;
    }
    if path.starts_with(home) {
        return false;
    }
    SYSTEM_TREES
        .iter()
        .any(|tree| starts_with_ignoring_case(path, Path::new(tree)))
        || SYSTEM_FOLDERS
            .iter()
            .any(|folder| equals_ignoring_case(path, Path::new(folder)))
}

fn starts_with_ignoring_case(path: &Path, prefix: &Path) -> bool {
    let mut path = path.components();
    prefix
        .components()
        .all(|want| path.next().is_some_and(|have| same_component(&have, &want)))
}

fn equals_ignoring_case(path: &Path, other: &Path) -> bool {
    path.components().count() == other.components().count()
        && starts_with_ignoring_case(path, other)
}

fn same_component(a: &std::path::Component, b: &std::path::Component) -> bool {
    a.as_os_str().to_string_lossy().to_lowercase() == b.as_os_str().to_string_lossy().to_lowercase()
}

/// The first reason `path` may not be deleted for good, if there is one.
/// Nothing on disk is touched.
///
/// # Errors
///
/// [`AtticError::Db`] when the store fails, [`AtticError::Io`] when the path
/// cannot be checked.
pub fn refusal(
    store: &Store,
    path: &Path,
    scope: &Scope,
    warnings: &[Warning],
) -> Result<Option<Refusal>> {
    if is_protected(path, scope.home, scope.roots) {
        return Ok(Some(Refusal::Protected));
    }
    if is_system_path(path, scope.home) {
        return Ok(Some(Refusal::SystemPath));
    }
    if !scope.roots.iter().any(|root| path.starts_with(root)) {
        return Ok(Some(Refusal::OutsideRoots));
    }
    if store.get(path)?.is_none() {
        return Ok(Some(Refusal::NotListed));
    }
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => return Ok(Some(Refusal::Symlink)),
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(AtticError::io(path, e)),
    }
    if warnings.contains(&Warning::UnsavedRepo) {
        return Ok(Some(Refusal::UnsavedWork));
    }
    Ok(None)
}

/// Deletes `path` and everything below it for good, and drops its rows.
///
/// The checks of [`refusal`] run again here, so a caller cannot skip them. The
/// delete is first written to the ledger, one line with the time, the path, the
/// files and the bytes; if that cannot be written nothing is deleted. A ledger
/// that reached [`LEDGER_MAX_BYTES`] is first moved to `<ledger>.1`, replacing
/// the older file there. Symlinks inside the folder are removed, never
/// followed. If `path` is already gone only its rows are dropped, and nothing
/// is logged.
///
/// `watch` is called every [`WATCH_EVERY`] removals with the files removed so
/// far, on the calling thread, so a terminal app can redraw and read a key
/// from it. Returning [`ControlFlow::Break`] stops the delete between two
/// removals. A stop, like a failure partway, leaves what was not reached on
/// disk; `delete_permanently` then rescans `path` with `cfg` so the rows match
/// the disk, and appends a `stopped` line to the ledger with the files removed
/// and the files expected (a line that cannot be written is ignored: the first
/// line already says what was meant to happen).
///
/// Once the path is gone the result is `Deleted` even when the store is busy:
/// the service drops the rows when FSEvents reports it.
///
/// # Errors
///
/// [`AtticError::Refused`] for a refusal, [`AtticError::Io`] for the ledger
/// or the delete, [`AtticError::Db`] when the store fails.
pub fn delete_permanently(
    store: &mut Store,
    path: &Path,
    scope: &Scope,
    warnings: &[Warning],
    ledger: Ledger,
    cfg: &Config,
    watch: &mut dyn FnMut(DeleteProgress) -> ControlFlow<()>,
) -> Result<DeleteOutcome> {
    if let Some(reason) = refusal(store, path, scope, warnings)? {
        return Err(AtticError::Refused {
            path: path.to_path_buf(),
            reason: reason.to_string(),
        });
    }
    let (bytes, files) = store.get(path)?.map_or((0, 0), |e| (e.size, e.files));
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Ok(DeleteOutcome::AlreadyGone {
                bytes: store.remove_subtree(path)?,
            });
        }
        Err(e) => return Err(AtticError::io(path, e)),
    };
    append_to_ledger(ledger, "delete", path, files, bytes, true)?;
    let removal = remove_tree(path, meta.is_dir(), watch);
    match removal.ended {
        Ended::Complete => {
            let _ = store.remove_subtree(path);
            record_system(
                Level::Notice,
                &format!("attic: permanently deleted {files} files, {}", human(bytes)),
            );
            Ok(DeleteOutcome::Deleted { bytes, files })
        }
        Ended::Stopped => {
            catch_up(store, path, cfg);
            let _ = append_to_ledger(ledger, "stopped", path, removal.files, files, false);
            record_system(
                Level::Notice,
                &format!(
                    "attic: stopped deleting after {} of {files} files",
                    removal.files
                ),
            );
            Ok(DeleteOutcome::Stopped {
                removed: removal.files,
                of: files,
            })
        }
        Ended::Failed(at, source) => {
            catch_up(store, path, cfg);
            let _ = append_to_ledger(ledger, "stopped", path, removal.files, files, false);
            Err(AtticError::io(at, source))
        }
    }
}

/// How a removal ended.
enum Ended {
    Complete,
    Stopped,
    Failed(PathBuf, io::Error),
}

struct Removal {
    /// Files (and symlinks) removed before it ended.
    files: u64,
    ended: Ended,
}

struct Walker<'a> {
    files: u64,
    steps: u64,
    watch: &'a mut dyn FnMut(DeleteProgress) -> ControlFlow<()>,
}

impl Walker<'_> {
    /// Counts one removal; true when the watcher asks to stop.
    fn step(&mut self) -> bool {
        self.steps += 1;
        self.steps.is_multiple_of(WATCH_EVERY)
            && (self.watch)(DeleteProgress { files: self.files }).is_break()
    }

    fn end(&self, ended: Ended) -> Removal {
        Removal {
            files: self.files,
            ended,
        }
    }
}

/// Removes `root` and everything below it. Folders are listed breadth first
/// and removed deepest first once their files are gone, so the walk needs no
/// recursion however deep the tree is. A symlink is a file here: it is removed,
/// never followed. Something that vanished while walking is not an error.
fn remove_tree(
    root: &Path,
    is_dir: bool,
    watch: &mut dyn FnMut(DeleteProgress) -> ControlFlow<()>,
) -> Removal {
    let mut walk = Walker {
        files: 0,
        steps: 0,
        watch,
    };
    if !is_dir {
        return match remove_ignoring_gone(fs::remove_file(root)) {
            Ok(()) => {
                walk.files = 1;
                walk.end(Ended::Complete)
            }
            Err(e) => walk.end(Ended::Failed(root.to_path_buf(), e)),
        };
    }
    let mut dirs = vec![root.to_path_buf()];
    let mut next = 0;
    while next < dirs.len() {
        let dir = dirs[next].clone();
        next += 1;
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return walk.end(Ended::Failed(dir, e)),
        };
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(e) => return walk.end(Ended::Failed(dir, e)),
            };
            let path = entry.path();
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => dirs.push(path),
                Ok(_) => {
                    if let Err(e) = remove_ignoring_gone(fs::remove_file(&path)) {
                        return walk.end(Ended::Failed(path, e));
                    }
                    walk.files += 1;
                    if walk.step() {
                        return walk.end(Ended::Stopped);
                    }
                }
                Err(e) => return walk.end(Ended::Failed(path, e)),
            }
        }
    }
    for dir in dirs.iter().rev() {
        if let Err(e) = remove_ignoring_gone(fs::remove_dir(dir)) {
            return walk.end(Ended::Failed(dir.clone(), e));
        }
        if walk.step() {
            return walk.end(Ended::Stopped);
        }
    }
    walk.end(Ended::Complete)
}

fn remove_ignoring_gone(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

/// Brings the rows under `path` in line with the disk after a delete that did
/// not finish. Best effort: the service would do it on the next event anyway.
fn catch_up(store: &mut Store, path: &Path, cfg: &Config) {
    let _ = match fs::symlink_metadata(path) {
        Ok(_) => scan_subtree(path, cfg).and_then(|rows| store.replace_subtree(path, &rows)),
        Err(_) => store.remove_subtree(path).map(|_| ()),
    };
}

/// Moves a ledger that reached [`LEDGER_MAX_BYTES`] to `<ledger>.1`, replacing
/// the older file there, so the ledger holds at most about two files of
/// history. Failing to rotate is not an error: the line still gets written, and
/// a record that is too long beats a delete that is not on record.
fn rotate_ledger(ledger: &Path) {
    let Ok(meta) = fs::metadata(ledger) else {
        return;
    };
    if meta.len() < LEDGER_MAX_BYTES {
        return;
    }
    let mut older = ledger.as_os_str().to_owned();
    older.push(".1");
    if let Err(e) = fs::rename(ledger, &older) {
        record_system(
            Level::Warning,
            &format!(
                "attic: could not rotate the deletions ledger ({:?})",
                e.kind()
            ),
        );
    }
}

/// One tab-separated line: the time, what happened (`delete`, or `stopped`
/// for a delete that did not finish), the path quoted and escaped (a file name
/// may hold a tab or a newline), and two counts. For `delete` they are the
/// files and the bytes; for `stopped` the files removed and the files expected.
/// `rotate` is false for the second line of a delete, so the pair stays in one
/// file.
fn append_to_ledger(
    ledger: Ledger,
    kind: &str,
    path: &Path,
    first: u64,
    second: u64,
    rotate: bool,
) -> Result<()> {
    let file_path = ledger.path;
    if let Some(dir) = file_path.parent() {
        fs::create_dir_all(dir).map_err(|e| AtticError::io(dir, e))?;
    }
    if rotate {
        rotate_ledger(file_path);
    }
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file_path)
        .map_err(|e| AtticError::io(file_path, e))?;
    writeln!(file, "{}\t{kind}\t{path:?}\t{first}\t{second}", ledger.now)
        .map_err(|e| AtticError::io(file_path, e))
}
