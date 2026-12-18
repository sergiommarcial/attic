use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use attic_core::cleanup::{
    DeleteOutcome, LEDGER_MAX_BYTES, Refusal, Scope, delete_permanently, refusal,
};
use attic_core::inventory::{Entry, Flags, Kind, Store, full_scan};
use attic_core::kernel::{AtticError, Config};
use attic_core::suggestions::Warning;

const NOW: i64 = 1_800_000_000;

struct Fixture {
    _dir: tempfile::TempDir,
    home: PathBuf,
    roots: Vec<PathBuf>,
    ledger: PathBuf,
    store: Store,
}

impl Fixture {
    fn new() -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().canonicalize().unwrap();
        let home = base.join("home");
        fs::create_dir_all(home.join("old/inner")).unwrap();
        fs::write(home.join("old/inner/a.bin"), vec![1u8; 100_000]).unwrap();
        fs::write(home.join("old/b.bin"), vec![1u8; 100_000]).unwrap();
        fs::write(home.join("big.bin"), vec![1u8; 100_000]).unwrap();
        fs::create_dir_all(home.join("keep")).unwrap();
        fs::write(home.join("keep/c.bin"), vec![1u8; 100_000]).unwrap();
        let mut store = Store::open_in_memory().unwrap();
        let cfg = Config {
            min_file_size: 50_000,
            ..Config::default()
        };
        full_scan(&mut store, std::slice::from_ref(&home), &cfg, &mut |_| {}).unwrap();
        Fixture {
            ledger: base.join("logs/deletions.log"),
            roots: vec![home.clone()],
            home,
            store,
            _dir: dir,
        }
    }

    fn scope(&self) -> Scope<'_> {
        Scope {
            home: &self.home,
            roots: &self.roots,
        }
    }

    fn delete(
        &mut self,
        path: &Path,
        warnings: &[Warning],
    ) -> attic_core::kernel::Result<DeleteOutcome> {
        let scope = Scope {
            home: &self.home,
            roots: &self.roots,
        };
        delete_permanently(&mut self.store, path, &scope, warnings, &self.ledger, NOW)
    }

    fn ledger_text(&self) -> String {
        fs::read_to_string(&self.ledger).unwrap_or_default()
    }
}

#[test]
fn a_folder_is_deleted_its_rows_go_and_the_totals_above_follow() {
    let mut f = Fixture::new();
    let folder = f.store.get(&f.home.join("old")).unwrap().unwrap();
    let home_before = f.store.get(&f.home).unwrap().unwrap().size;
    let outcome = f.delete(&f.home.join("old"), &[]).unwrap();
    assert_eq!(
        outcome,
        DeleteOutcome::Deleted {
            bytes: folder.size,
            files: folder.files
        }
    );
    assert!(!f.home.join("old").exists());
    assert!(f.store.get(&f.home.join("old")).unwrap().is_none());
    assert_eq!(
        f.store.get(&f.home).unwrap().unwrap().size,
        home_before - folder.size
    );
    assert!(f.home.join("keep/c.bin").exists(), "a sibling stays");
}

#[test]
fn a_file_is_deleted() {
    let mut f = Fixture::new();
    let outcome = f.delete(&f.home.join("big.bin"), &[]).unwrap();
    assert!(matches!(outcome, DeleteOutcome::Deleted { files: 1, .. }));
    assert!(!f.home.join("big.bin").exists());
    assert!(f.store.get(&f.home.join("big.bin")).unwrap().is_none());
}

#[test]
fn every_delete_is_written_to_the_ledger_before_it_happens() {
    let mut f = Fixture::new();
    f.delete(&f.home.join("old"), &[]).unwrap();
    let line = f.ledger_text();
    assert!(
        line.starts_with(&format!("{NOW}\tdelete\t{:?}\t", f.home.join("old"))),
        "{line}"
    );
    assert!(line.ends_with('\n'));
    assert_eq!(line.lines().count(), 1);
}

#[test]
fn a_ledger_that_cannot_be_written_stops_the_delete() {
    let mut f = Fixture::new();
    // A file where the ledger's folder should be.
    fs::create_dir_all(f.ledger.parent().unwrap().parent().unwrap()).unwrap();
    fs::write(f.ledger.parent().unwrap(), b"not a folder").unwrap();
    let err = f.delete(&f.home.join("old"), &[]).unwrap_err();
    assert!(matches!(err, AtticError::Io { .. }), "{err}");
    assert!(f.home.join("old/b.bin").exists(), "nothing was deleted");
    assert!(f.store.get(&f.home.join("old")).unwrap().is_some());
}

fn rotated(ledger: &Path) -> PathBuf {
    let mut name = ledger.as_os_str().to_owned();
    name.push(".1");
    PathBuf::from(name)
}

fn fill_ledger(f: &Fixture, bytes: u64, marker: &str) {
    fs::create_dir_all(f.ledger.parent().unwrap()).unwrap();
    let line = format!("{marker}\n");
    let mut text = String::new();
    while (text.len() as u64) < bytes {
        text.push_str(&line);
    }
    text.truncate(bytes as usize);
    fs::write(&f.ledger, text).unwrap();
}

#[test]
fn a_ledger_under_the_cap_is_only_appended_to() {
    let mut f = Fixture::new();
    fill_ledger(&f, LEDGER_MAX_BYTES - 1, "older");
    f.delete(&f.home.join("big.bin"), &[]).unwrap();
    assert!(!rotated(&f.ledger).exists());
    let text = f.ledger_text();
    assert!(text.starts_with("older\n"), "the old lines stay");
    assert!(text.contains("\tdelete\t"), "and the new one is added");
}

#[test]
fn a_ledger_at_the_cap_is_rotated_before_the_next_line() {
    let mut f = Fixture::new();
    fill_ledger(&f, LEDGER_MAX_BYTES, "older");
    f.delete(&f.home.join("big.bin"), &[]).unwrap();
    let old = fs::read_to_string(rotated(&f.ledger)).unwrap();
    assert_eq!(old.len() as u64, LEDGER_MAX_BYTES);
    assert!(old.starts_with("older\n"));
    let fresh = f.ledger_text();
    assert_eq!(fresh.lines().count(), 1, "{fresh}");
    assert!(fresh.contains("\tdelete\t"), "{fresh}");
}

#[test]
fn a_second_rotation_replaces_the_older_file() {
    let mut f = Fixture::new();
    fill_ledger(&f, LEDGER_MAX_BYTES, "second");
    fs::write(rotated(&f.ledger), "first\n").unwrap();
    f.delete(&f.home.join("big.bin"), &[]).unwrap();
    let old = fs::read_to_string(rotated(&f.ledger)).unwrap();
    assert!(
        old.starts_with("second\n"),
        "one older file is kept, not two"
    );
    assert!(!old.contains("first"));
}

#[test]
fn a_rotation_that_fails_still_records_the_delete() {
    let mut f = Fixture::new();
    fill_ledger(&f, LEDGER_MAX_BYTES, "older");
    // A folder with something in it cannot be replaced by a file.
    fs::create_dir_all(rotated(&f.ledger).join("blocker")).unwrap();
    f.delete(&f.home.join("big.bin"), &[]).unwrap();
    assert!(!f.home.join("big.bin").exists(), "the delete went ahead");
    let text = f.ledger_text();
    assert!(text.starts_with("older\n"), "the ledger kept growing");
    assert!(text.contains("\tdelete\t"), "and the delete is on record");
}

#[test]
fn a_path_that_is_already_gone_only_loses_its_rows_and_is_not_logged() {
    let mut f = Fixture::new();
    fs::remove_dir_all(f.home.join("old")).unwrap();
    let outcome = f.delete(&f.home.join("old"), &[]).unwrap();
    assert!(matches!(outcome, DeleteOutcome::AlreadyGone { bytes } if bytes > 0));
    assert!(f.store.get(&f.home.join("old")).unwrap().is_none());
    assert_eq!(f.ledger_text(), "");
}

#[test]
fn protected_paths_are_refused() {
    let mut f = Fixture::new();
    for path in [f.home.clone(), f.home.join("Documents")] {
        assert_eq!(
            refusal(&f.store, &path, &f.scope(), &[]).unwrap(),
            Some(Refusal::Protected),
            "{}",
            path.display()
        );
    }
    let err = f.delete(&f.home.clone(), &[]).unwrap_err();
    assert!(matches!(err, AtticError::Refused { .. }), "{err}");
    assert!(f.home.join("old").exists());
}

#[test]
fn system_and_applications_paths_are_refused_whatever_is_inside() {
    let f = Fixture::new();
    let home = f.home.clone();
    for path in [
        "/System/Library/CoreServices",
        "/usr/local/bin/tool",
        "/bin/ls",
        "/sbin/mount",
        "/private/etc/hosts",
        "/Library/Caches/com.apple.x",
        "/cores/core.123",
        "/Applications",
        "/Applications/Xcode.app/Contents",
        "/opt/homebrew/bin/brew",
        "/Users",
        "/Volumes",
    ] {
        assert_eq!(
            refusal(&f.store, Path::new(path), &f.scope(), &[]).unwrap(),
            Some(Refusal::SystemPath),
            "{path}"
        );
    }
    let apps = home.join("Applications/Tool.app");
    assert_eq!(
        refusal(&f.store, &apps, &f.scope(), &[]).unwrap(),
        Some(Refusal::SystemPath),
        "the per-user Applications folder"
    );
}

#[test]
fn the_system_list_ignores_case_because_the_volume_does() {
    let f = Fixture::new();
    for path in ["/applications/Foo.app", "/SYSTEM/Library", "/users"] {
        assert_eq!(
            refusal(&f.store, Path::new(path), &f.scope(), &[]).unwrap(),
            Some(Refusal::SystemPath),
            "{path}"
        );
    }
}

#[test]
fn folders_inside_users_and_volumes_are_not_system_paths() {
    let f = Fixture::new();
    for path in [
        "/Users/someone/stuff",
        "/Volumes/Data/stuff",
        "/Applicationsx/a",
    ] {
        assert_ne!(
            refusal(&f.store, Path::new(path), &f.scope(), &[]).unwrap(),
            Some(Refusal::SystemPath),
            "{path}"
        );
    }
}

#[test]
fn a_dot_dot_path_cannot_reach_a_system_folder_through_a_root() {
    let f = Fixture::new();
    let sneaky = f.home.join("old/../../../../../../Applications/Tool.app");
    let found = refusal(&f.store, &sneaky, &f.scope(), &[]).unwrap();
    assert!(found.is_some(), "{sneaky:?}");
}

#[test]
fn a_system_path_is_refused_by_delete_and_nothing_is_touched() {
    let mut f = Fixture::new();
    let err = f.delete(Path::new("/Applications"), &[]).unwrap_err();
    assert!(matches!(err, AtticError::Refused { .. }), "{err}");
    assert_eq!(f.ledger_text(), "");
}

#[test]
fn a_path_outside_every_root_is_refused() {
    let mut f = Fixture::new();
    f.roots = vec![f.home.join("keep")];
    assert_eq!(
        refusal(&f.store, &f.home.join("old"), &f.scope(), &[]).unwrap(),
        Some(Refusal::OutsideRoots)
    );
    assert!(f.delete(&f.home.join("old"), &[]).is_err());
    assert!(f.home.join("old/b.bin").exists());
}

#[test]
fn a_path_attic_does_not_list_is_refused() {
    let mut f = Fixture::new();
    fs::create_dir_all(f.home.join("unlisted")).unwrap();
    fs::write(f.home.join("unlisted/x.bin"), b"x").unwrap();
    assert_eq!(
        refusal(&f.store, &f.home.join("unlisted"), &f.scope(), &[]).unwrap(),
        Some(Refusal::NotListed)
    );
    assert!(f.delete(&f.home.join("unlisted"), &[]).is_err());
    assert!(f.home.join("unlisted/x.bin").exists());
}

#[test]
fn a_symlink_is_refused_and_what_it_points_at_is_untouched() {
    let mut f = Fixture::new();
    let outside = f.home.join("keep");
    let link = f.home.join("link");
    symlink(&outside, &link).unwrap();
    f.store
        .transaction(|tx| {
            tx.put_entry(&Entry {
                path: link.clone(),
                kind: Kind::Dir,
                size: 1,
                files: 0,
                small_files: 0,
                small_bytes: 0,
                newest_mtime: 0,
                last_used: None,
                flags: Flags::empty(),
            })
        })
        .unwrap();
    assert_eq!(
        refusal(&f.store, &link, &f.scope(), &[]).unwrap(),
        Some(Refusal::Symlink)
    );
    assert!(f.delete(&link, &[]).is_err());
    assert!(link.symlink_metadata().is_ok());
    assert!(outside.join("c.bin").exists());
}

#[test]
fn a_symlink_inside_a_deleted_folder_is_removed_without_following_it() {
    let mut f = Fixture::new();
    symlink(f.home.join("keep"), f.home.join("old/link")).unwrap();
    f.delete(&f.home.join("old"), &[]).unwrap();
    assert!(!f.home.join("old").exists());
    assert!(f.home.join("keep/c.bin").exists(), "the target stays");
}

#[test]
fn unsaved_git_work_is_refused() {
    let mut f = Fixture::new();
    assert_eq!(
        refusal(
            &f.store,
            &f.home.join("old"),
            &f.scope(),
            &[Warning::UnsavedRepo]
        )
        .unwrap(),
        Some(Refusal::UnsavedWork)
    );
    assert!(
        f.delete(&f.home.join("old"), &[Warning::UnsavedRepo])
            .is_err()
    );
    assert!(f.home.join("old/b.bin").exists());
    assert_eq!(f.ledger_text(), "", "a refusal is not a delete");
}

#[test]
fn other_warnings_do_not_stop_a_delete() {
    let f = Fixture::new();
    let warnings = [Warning::RecentlyUsed, Warning::LibraryBundle];
    assert_eq!(
        refusal(&f.store, &f.home.join("old"), &f.scope(), &warnings).unwrap(),
        None
    );
}

#[test]
fn a_refusal_says_why_in_words() {
    for (refusal, text) in [
        (Refusal::Protected, "top-level"),
        (Refusal::OutsideRoots, "scanned"),
        (Refusal::NotListed, "list"),
        (Refusal::Symlink, "symlink"),
        (Refusal::UnsavedWork, "unsaved"),
        (Refusal::SystemPath, "system"),
    ] {
        assert!(refusal.to_string().contains(text), "{refusal:?}");
    }
}
