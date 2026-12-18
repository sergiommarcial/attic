//! Asking the machine: Spotlight (`mdls`) for when a path was last used and
//! `git` for unsaved work.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use super::probe::{LocalSnapshots, Probe};

/// How deep below a suggestion to look for git repositories.
const REPO_SEARCH_DEPTH: usize = 3;

/// How long `tmutil` may take before the answer is "none" (ADR-011).
const TMUTIL_LIMIT: Duration = Duration::from_secs(3);

/// Asks Spotlight (`mdls`), `git` and `tmutil`.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemProbe;

impl Probe for SystemProbe {
    fn last_used(&self, path: &Path) -> Option<i64> {
        let out = Command::new("mdls")
            .args(["-raw", "-name", "kMDItemLastUsedDate"])
            .arg(path)
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| parse_mdls(&String::from_utf8_lossy(&out.stdout)))
            .flatten()
    }

    fn repo_has_unsaved_work(&self, path: &Path) -> bool {
        let mut repos = Vec::new();
        find_repos(path, REPO_SEARCH_DEPTH, &mut repos);
        repos.iter().any(|repo| unsaved(repo))
            || enclosing_repo(path).is_some_and(|repo| path_unsaved(repo, path))
    }

    fn local_snapshots(&self) -> Option<LocalSnapshots> {
        let out = run_limited(
            Command::new("tmutil").args(["listlocalsnapshotdates", "/"]),
            TMUTIL_LIMIT,
        )?;
        parse_snapshot_dates(&out)
    }
}

/// Runs `cmd` and returns its standard output, or `None` when it cannot
/// start, fails, or takes longer than `limit` (it is killed then).
fn run_limited(cmd: &mut Command, limit: Duration) -> Option<String> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let start = Instant::now();
    loop {
        match child.try_wait().ok()? {
            Some(status) if status.success() => break,
            Some(_) => return None,
            None if start.elapsed() >= limit => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            None => std::thread::sleep(Duration::from_millis(10)),
        }
    }
    let mut text = String::new();
    std::io::Read::read_to_string(&mut child.stdout.take()?, &mut text).ok()?;
    Some(text)
}

/// Reads `tmutil listlocalsnapshotdates` output: a header line, then one
/// `YYYY-MM-DD-HHMMSS` local time per line. Lines in any other shape are
/// ignored, so a changed format reads as no snapshots rather than a wrong
/// count.
fn parse_snapshot_dates(text: &str) -> Option<LocalSnapshots> {
    let times: Vec<i64> = text.lines().filter_map(snapshot_time).collect();
    Some(LocalSnapshots {
        count: times.len(),
        oldest: *times.iter().min()?,
    })
}

fn snapshot_time(line: &str) -> Option<i64> {
    let b = line.trim().as_bytes();
    let digits = |from: usize, len: usize| -> Option<i32> {
        let part = b.get(from..from + len)?;
        part.iter()
            .all(u8::is_ascii_digit)
            .then(|| std::str::from_utf8(part).ok()?.parse().ok())?
    };
    if b.len() != 17 || b[4] != b'-' || b[7] != b'-' || b[10] != b'-' {
        return None;
    }
    // SAFETY: an all-zero `tm` is valid; `mktime` fills in the rest.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    tm.tm_year = digits(0, 4)? - 1900;
    tm.tm_mon = digits(5, 2)? - 1;
    tm.tm_mday = digits(8, 2)?;
    tm.tm_hour = digits(11, 2)?;
    tm.tm_min = digits(13, 2)?;
    tm.tm_sec = digits(15, 2)?;
    tm.tm_isdst = -1;
    // SAFETY: `tm` is a valid, initialised struct.
    let t = unsafe { libc::mktime(&mut tm) };
    (t != -1).then_some(t)
}

fn find_repos(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if dir.join(".git").exists() {
        out.push(dir.to_path_buf());
    }
    if depth == 0 {
        return;
    }
    let Ok(listing) = std::fs::read_dir(dir) else {
        return;
    };
    for child in listing.flatten() {
        let is_dir = child.file_type().is_ok_and(|t| t.is_dir());
        if is_dir && child.file_name() != ".git" {
            find_repos(&child.path(), depth - 1, out);
        }
    }
}

/// Runs `git` in `repo`. No optional locks: `status` must not rewrite
/// `.git/index` (which would make the repo look used). No fsmonitor: a
/// repo's own config must not get to run a program just because attic
/// looked at it. Literal pathspecs: a folder called `keep*` is that folder,
/// not a pattern.
fn git(repo: &Path, args: &[&str]) -> Option<Output> {
    Command::new("git")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .args(["--literal-pathspecs", "-c", "core.fsmonitor=false", "-C"])
        .arg(repo)
        .args(args)
        .output()
        .ok()
}

/// Whether `git args` prints something. Unknown (git failed) counts as yes:
/// a warning that is wrong costs a keypress, a missing one can cost work.
fn prints(repo: &Path, args: &[&str]) -> bool {
    git(repo, args).is_none_or(|o| !o.status.success() || !o.stdout.is_empty())
}

/// The nearest repository above `path`, if `path` sits inside one.
fn enclosing_repo(path: &Path) -> Option<&Path> {
    path.ancestors()
        .skip(1)
        .find(|dir| dir.join(".git").exists())
}

/// Whether anything under `path` is changed or untracked (and not ignored)
/// in the repository around it. Stashes and unpushed branches are about the
/// whole repo and say nothing about what is lost by moving one folder.
fn path_unsaved(repo: &Path, path: &Path) -> bool {
    let Some(path) = path.to_str() else {
        return true;
    };
    prints(repo, &["status", "--porcelain", "--", path])
}

fn unsaved(repo: &Path) -> bool {
    // Changes, stashes (invisible to `status`), and commits on any local
    // branch that no remote has.
    if prints(repo, &["status", "--porcelain"])
        || prints(repo, &["stash", "list"])
        || prints(
            repo,
            &[
                "log",
                "--branches",
                "--not",
                "--remotes",
                "-1",
                "--format=%H",
            ],
        )
    {
        return true;
    }
    match git(repo, &["rev-list", "--count", "@{u}..HEAD"]) {
        Some(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).trim() != "0",
        _ => {
            git(repo, &["rev-parse", "--verify", "-q", "HEAD"]).is_some_and(|o| o.status.success())
        }
    }
}

/// Parses `mdls -raw` output such as `2026-10-30 14:22:05 +0000`.
pub fn parse_mdls(text: &str) -> Option<i64> {
    let mut parts = text.split_whitespace();
    let (date, time, zone) = (parts.next()?, parts.next()?, parts.next()?);
    let mut d = date.split('-').map(|n| n.parse::<i64>().ok());
    let (y, m, day) = (d.next()??, d.next()??, d.next()??);
    let mut t = time.split(':').map(|n| n.parse::<i64>().ok());
    let (h, min, s) = (t.next()??, t.next()??, t.next()??);
    let sign = if zone.starts_with('-') { -1 } else { 1 };
    let zone: i64 = zone.get(1..)?.parse().ok()?;
    let offset = sign * ((zone / 100) * 3600 + (zone % 100) * 60);
    if !(1..=12).contains(&m) || !(1..=31).contains(&day) {
        return None;
    }
    Some(days_from_civil(y, m, day) * 86_400 + h * 3600 + min * 60 + s - offset)
}

/// Days since 1970-01-01 for a proleptic Gregorian date (Howard Hinnant's
/// algorithm).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    const TMUTIL_TWO: &str = "Snapshot dates for disk /:\n2026-12-18-090000\n2026-12-20-120000\n";

    #[test]
    fn snapshot_dates_give_a_count_and_the_oldest() {
        let found = parse_snapshot_dates(TMUTIL_TWO).unwrap();
        assert_eq!(found.count, 2);
        let first = snapshot_time("2026-12-18-090000").unwrap();
        let second = snapshot_time("2026-12-20-120000").unwrap();
        assert_eq!(found.oldest, first);
        assert_eq!(second - first, 2 * 86_400 + 3 * 3_600);
    }

    #[test]
    fn snapshot_dates_order_does_not_matter() {
        let text = "Snapshot dates for disk /:\n2026-12-20-120000\n2026-12-18-090000\n";
        assert_eq!(
            parse_snapshot_dates(text).unwrap().oldest,
            snapshot_time("2026-12-18-090000").unwrap()
        );
    }

    #[test]
    fn no_snapshots_or_a_format_we_do_not_know_read_as_none() {
        assert_eq!(parse_snapshot_dates("Snapshot dates for disk /:\n"), None);
        assert_eq!(parse_snapshot_dates(""), None);
        let other = "Snapshot dates for disk /:\ncom.apple.TimeMachine.2026-12-18-090000.local\n";
        assert_eq!(parse_snapshot_dates(other), None);
        assert_eq!(snapshot_time("2026-12-18-09000x"), None);
        assert_eq!(snapshot_time("2026-12-18 090000"), None);
        assert_eq!(snapshot_time("2026-12-18-0900000"), None);
    }

    #[test]
    fn a_command_that_hangs_is_killed_after_the_limit() {
        let start = Instant::now();
        let out = run_limited(Command::new("sleep").arg("30"), Duration::from_millis(200));
        assert_eq!(out, None);
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn a_command_that_fails_or_is_missing_gives_none() {
        assert_eq!(run_limited(&mut Command::new("false"), TMUTIL_LIMIT), None);
        assert_eq!(
            run_limited(&mut Command::new("/no/such/attic/tool"), TMUTIL_LIMIT),
            None
        );
        assert_eq!(
            run_limited(Command::new("echo").arg("hi"), TMUTIL_LIMIT).as_deref(),
            Some("hi\n")
        );
    }
    use std::path::Path;
    use std::process::Command;

    #[test]
    fn parses_mdls_date() {
        assert_eq!(
            parse_mdls("2026-10-30 14:22:05 +0000\n"),
            Some(1_793_370_125)
        );
        assert_eq!(parse_mdls("1970-01-01 00:00:00 +0000"), Some(0));
    }

    #[test]
    fn mdls_null_and_junk_are_none() {
        assert_eq!(parse_mdls("(null)"), None);
        assert_eq!(parse_mdls(""), None);
        assert_eq!(parse_mdls("yesterday"), None);
    }

    #[test]
    fn last_used_of_a_fresh_file_does_not_fail() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("x.txt");
        std::fs::write(&file, b"x").unwrap();
        // Spotlight may or may not know a temp file; it must not error.
        let _ = SystemProbe.last_used(&file);
    }

    fn git(dir: &Path, args: &[&str]) {
        let ok = Command::new("git")
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(["-c", "init.defaultBranch=main"])
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .unwrap()
            .status
            .success();
        assert!(ok, "git {args:?}");
    }

    /// A clone of a bare remote with one pushed commit.
    fn synced_repo() -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let remote = dir.path().join("remote.git");
        let work = dir.path().join("projects/work");
        std::fs::create_dir_all(&remote).unwrap();
        git(&remote, &["init", "-q", "--bare"]);
        git(
            dir.path(),
            &[
                "clone",
                "-q",
                remote.to_str().unwrap(),
                work.to_str().unwrap(),
            ],
        );
        std::fs::write(work.join("a.txt"), b"a").unwrap();
        git(&work, &["add", "a.txt"]);
        git(&work, &["commit", "-q", "-m", "a"]);
        git(&work, &["push", "-q", "-u", "origin", "HEAD"]);
        (dir, work)
    }

    #[test]
    fn clean_pushed_repo_is_saved() {
        let (dir, _work) = synced_repo();
        assert!(!SystemProbe.repo_has_unsaved_work(&dir.path().join("projects")));
    }

    #[test]
    fn dirty_repo_is_unsaved() {
        let (dir, work) = synced_repo();
        std::fs::write(work.join("b.txt"), b"b").unwrap();
        assert!(SystemProbe.repo_has_unsaved_work(&dir.path().join("projects")));
    }

    #[test]
    fn unpushed_commit_is_unsaved() {
        let (_dir, work) = synced_repo();
        std::fs::write(work.join("b.txt"), b"b").unwrap();
        git(&work, &["add", "b.txt"]);
        git(&work, &["commit", "-q", "-m", "b"]);
        assert!(SystemProbe.repo_has_unsaved_work(&work));
    }

    /// A commit on a new local branch, then back on `main`.
    fn commit_on_other_branch(work: &Path, branch: &str) {
        git(work, &["checkout", "-q", "-b", branch]);
        std::fs::write(work.join("c.txt"), b"c").unwrap();
        git(work, &["add", "c.txt"]);
        git(work, &["commit", "-q", "-m", "c"]);
        git(work, &["checkout", "-q", "main"]);
    }

    #[test]
    fn unpushed_commit_on_another_branch_is_unsaved() {
        let (_dir, work) = synced_repo();
        commit_on_other_branch(&work, "feature");
        assert!(SystemProbe.repo_has_unsaved_work(&work));
    }

    #[test]
    fn pushed_other_branch_is_saved() {
        let (_dir, work) = synced_repo();
        commit_on_other_branch(&work, "feature");
        git(&work, &["push", "-q", "-u", "origin", "feature"]);
        assert!(!SystemProbe.repo_has_unsaved_work(&work));
    }

    #[test]
    fn stash_is_unsaved_until_dropped() {
        let (_dir, work) = synced_repo();
        std::fs::write(work.join("a.txt"), b"changed").unwrap();
        git(&work, &["stash", "push", "-q"]);
        assert!(SystemProbe.repo_has_unsaved_work(&work));
        git(&work, &["stash", "drop", "-q"]);
        assert!(!SystemProbe.repo_has_unsaved_work(&work));
    }

    /// Commits and pushes `files` (paths relative to `work`).
    fn push_files(work: &Path, files: &[(&str, &str)]) {
        for (name, body) in files {
            let file = work.join(name);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, body).unwrap();
            git(work, &["add", name]);
        }
        git(work, &["commit", "-q", "-m", "files"]);
        git(work, &["push", "-q"]);
    }

    #[test]
    fn untracked_folder_inside_a_repo_is_unsaved() {
        let (_dir, work) = synced_repo();
        std::fs::create_dir_all(work.join("data")).unwrap();
        std::fs::write(work.join("data/f.txt"), b"f").unwrap();
        assert!(SystemProbe.repo_has_unsaved_work(&work.join("data")));
    }

    #[test]
    fn folder_name_with_glob_characters_is_matched_literally() {
        let (_dir, work) = synced_repo();
        let folder = work.join("Footage [2023]*");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("f.txt"), b"f").unwrap();
        assert!(SystemProbe.repo_has_unsaved_work(&folder));
    }

    #[test]
    fn glob_characters_do_not_match_siblings() {
        let (_dir, work) = synced_repo();
        push_files(&work, &[("keep*/f.txt", "f")]);
        std::fs::create_dir_all(work.join("keep2")).unwrap();
        std::fs::write(work.join("keep2/x.txt"), b"x").unwrap();
        assert!(!SystemProbe.repo_has_unsaved_work(&work.join("keep*")));
    }

    #[test]
    fn modified_tracked_file_inside_a_repo_is_unsaved() {
        let (_dir, work) = synced_repo();
        std::fs::write(work.join("a.txt"), b"changed").unwrap();
        assert!(SystemProbe.repo_has_unsaved_work(&work.join("a.txt")));
    }

    #[test]
    fn clean_tracked_folder_inside_a_repo_is_saved() {
        let (_dir, work) = synced_repo();
        push_files(&work, &[("docs/d.txt", "d")]);
        assert!(!SystemProbe.repo_has_unsaved_work(&work.join("docs")));
    }

    #[test]
    fn changes_elsewhere_in_the_repo_do_not_warn() {
        let (_dir, work) = synced_repo();
        push_files(&work, &[("docs/d.txt", "d")]);
        std::fs::create_dir_all(work.join("other")).unwrap();
        std::fs::write(work.join("other/x.txt"), b"x").unwrap();
        assert!(!SystemProbe.repo_has_unsaved_work(&work.join("docs")));
    }

    #[test]
    fn repo_wide_state_does_not_warn_for_a_folder_inside() {
        let (_dir, work) = synced_repo();
        push_files(&work, &[("docs/d.txt", "d")]);
        commit_on_other_branch(&work, "feature");
        std::fs::write(work.join("a.txt"), b"changed").unwrap();
        git(&work, &["stash", "push", "-q"]);
        assert!(!SystemProbe.repo_has_unsaved_work(&work.join("docs")));
    }

    #[test]
    fn ignored_folder_inside_a_repo_is_saved() {
        let (_dir, work) = synced_repo();
        push_files(&work, &[(".gitignore", "node_modules/\n")]);
        std::fs::create_dir_all(work.join("node_modules")).unwrap();
        std::fs::write(work.join("node_modules/f.js"), b"f").unwrap();
        assert!(!SystemProbe.repo_has_unsaved_work(&work.join("node_modules")));
    }

    #[test]
    fn empty_repo_is_saved() {
        let dir = tempfile::tempdir().unwrap();
        git(dir.path(), &["init", "-q"]);
        assert!(!SystemProbe.repo_has_unsaved_work(dir.path()));
    }

    #[test]
    fn repo_without_upstream_with_commits_is_unsaved() {
        let dir = tempfile::tempdir().unwrap();
        git(dir.path(), &["init", "-q"]);
        std::fs::write(dir.path().join("a.txt"), b"a").unwrap();
        git(dir.path(), &["add", "a.txt"]);
        git(dir.path(), &["commit", "-q", "-m", "a"]);
        assert!(SystemProbe.repo_has_unsaved_work(dir.path()));
    }

    #[test]
    fn no_repo_is_saved() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("a/b")).unwrap();
        assert!(!SystemProbe.repo_has_unsaved_work(dir.path()));
    }

    #[test]
    fn git_probe_runs_no_repo_hooks_and_writes_nothing() {
        let (dir, work) = synced_repo();
        let marker = dir.path().join("fsmonitor-ran");
        let hook = dir.path().join("hook.sh");
        std::fs::write(&hook, format!("#!/bin/sh\ntouch {}\n", marker.display())).unwrap();
        std::fs::set_permissions(&hook, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
        git(&work, &["config", "core.fsmonitor", hook.to_str().unwrap()]);
        // A changed mtime makes git want to refresh (and write) the index.
        std::fs::write(work.join("a.txt"), b"a").unwrap();
        let index = std::fs::metadata(work.join(".git/index"))
            .unwrap()
            .modified()
            .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1100));
        let _ = SystemProbe.repo_has_unsaved_work(&work);
        assert!(!marker.exists(), "core.fsmonitor ran");
        let after = std::fs::metadata(work.join(".git/index"))
            .unwrap()
            .modified()
            .unwrap();
        assert_eq!(index, after, ".git/index was rewritten");
    }

    #[test]
    fn repos_deeper_than_three_levels_are_not_searched() {
        let dir = tempfile::tempdir().unwrap();
        let deep = dir.path().join("1/2/3/4");
        std::fs::create_dir_all(&deep).unwrap();
        git(&deep, &["init", "-q"]);
        std::fs::write(deep.join("a.txt"), b"a").unwrap();
        assert!(!SystemProbe.repo_has_unsaved_work(dir.path()));
    }
}
