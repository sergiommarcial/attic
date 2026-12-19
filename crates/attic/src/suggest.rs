//! `attic suggest`: the suggestion list, printed, without the terminal app.

use std::io::{ErrorKind, Write};
use std::os::unix::ffi::OsStrExt;

use attic_core::inventory::{Kind, Store};
use attic_core::kernel::{AtticError, Config, Paths, Result, age, human, load_config, roots};
use attic_core::suggestions::{
    LocalSnapshots, Probe, SkipReason, Skipped, Suggestion, Suggestions, Warning, suggest,
    suggest_explained,
};
use serde_json::{Value, json};

use crate::commands::snapshot_notice;
use crate::tui::ui::display_path;

/// How the list is printed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// One line per item, for people.
    Text,
    /// One JSON document, for scripts.
    Json,
}

/// What `attic suggest` was asked for.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub format: Format,
    /// Add each item's rank score, and list the big candidates left out and why.
    pub explain: bool,
    /// The most top-level items to list.
    pub limit: usize,
}

impl Options {
    /// The options for the command line's `--json`, `--explain` and `--limit`.
    pub fn from_flags(json: bool, explain: bool, limit: usize) -> Options {
        Options {
            format: if json { Format::Json } else { Format::Text },
            explain,
            limit,
        }
    }
}

/// Prints the suggestions found in the database, never writing to it.
///
/// # Errors
///
/// [`AtticError::Command`] when there is no database or no scan has
/// finished, otherwise [`AtticError::Db`] or [`AtticError::Io`].
pub fn run(
    paths: &Paths,
    now: i64,
    probe: &dyn Probe,
    opts: Options,
    out: &mut dyn Write,
) -> Result<()> {
    if !paths.db.exists() {
        return Err(no_scan());
    }
    let store = Store::open(&paths.db)?;
    let cfg = load_config(paths);
    print(&store, &cfg, paths, now, probe, opts, out)
}

fn no_scan() -> AtticError {
    AtticError::Command {
        program: "suggest".into(),
        message: "no scan has finished yet; see `attic status`".into(),
    }
}

fn print(
    store: &Store,
    cfg: &Config,
    paths: &Paths,
    now: i64,
    probe: &dyn Probe,
    opts: Options,
    out: &mut dyn Write,
) -> Result<()> {
    if store.scan_done_at()?.is_none() {
        return Err(no_scan());
    }
    let roots = roots(cfg, &paths.home);
    let candidates = store.candidates(cfg.min_file_size)?;
    let (found, skipped) = if opts.explain {
        suggest_explained(&candidates, &paths.home, &roots, now, probe, opts.limit)
    } else {
        (
            suggest(&candidates, &paths.home, &roots, now, probe, opts.limit),
            Vec::new(),
        )
    };
    let snapshots = probe.local_snapshots();
    let text = match opts.format {
        Format::Text => text(
            &found,
            &skipped,
            &paths.home,
            opts.explain,
            snapshots.map(|s| snapshot_notice(&s, now)),
        ),
        Format::Json => format!(
            "{}\n",
            json_document(&found, &skipped, opts.explain, snapshots.map(|s| (s, now)))
        ),
    };
    match out.write_all(text.as_bytes()) {
        // `attic suggest | head` closes the pipe early; that is not a failure.
        Err(e) if e.kind() == ErrorKind::BrokenPipe => Ok(()),
        other => other.map_err(|e| AtticError::io("standard output", e)),
    }
}

fn text(
    found: &Suggestions,
    skipped: &[Skipped],
    home: &std::path::Path,
    explain: bool,
    notice: Option<String>,
) -> String {
    let mut out = String::new();
    if found.items.is_empty() {
        out.push_str("Nothing to suggest.\n");
        skipped_lines(&mut out, skipped, home);
        return out;
    }
    for item in &found.items {
        text_line(&mut out, item, home, 0, explain);
        for nested in &item.nested {
            text_line(&mut out, nested, home, 1, explain);
        }
    }
    out.push_str(&format!("Could free {}\n", human(found.total)));
    if let Some(notice) = notice {
        out.push_str(&format!("{notice}\n"));
    }
    skipped_lines(&mut out, skipped, home);
    out
}

/// How many left-out candidates `--explain` lists, biggest first.
const SKIPPED_SHOWN: usize = 10;

fn skipped_lines(out: &mut String, skipped: &[Skipped], home: &std::path::Path) {
    if skipped.is_empty() {
        return;
    }
    out.push_str("\nNot suggested:\n");
    for k in skipped.iter().take(SKIPPED_SHOWN) {
        out.push_str(&format!(
            "{:>8}  {}  {}\n",
            human(k.size),
            display_path(&k.path, home),
            reason_text(&k.reason, home),
        ));
    }
    if skipped.len() > SKIPPED_SHOWN {
        out.push_str(&format!(
            "  and {} smaller\n",
            skipped.len() - SKIPPED_SHOWN
        ));
    }
}

fn reason_text(reason: &SkipReason, home: &std::path::Path) -> String {
    match reason {
        SkipReason::Unreadable => "could not be read, so its size is not trusted".into(),
        SkipReason::Protected => {
            "a scan root or standard home folder, never suggested whole".into()
        }
        SkipReason::DefersToChild(c) => {
            format!("most of it is {}, suggested instead", display_path(c, home))
        }
        SkipReason::UsedRecentlyAndHoldsOlder => {
            "used this week; older things inside it are suggested instead".into()
        }
        SkipReason::ContainsPick(p) => {
            format!("holds a better pick, {}", display_path(p, home))
        }
        SkipReason::NestedFull(p) => format!(
            "inside {}, which lists enough already",
            display_path(p, home)
        ),
        SkipReason::BeyondLimit => "ranked below the last item the list has room for".into(),
    }
}

fn text_line(
    out: &mut String,
    s: &Suggestion,
    home: &std::path::Path,
    depth: usize,
    explain: bool,
) {
    let indent = "  ".repeat(depth);
    let mut tags: Vec<String> = s
        .warnings
        .iter()
        .map(|w| format!("!{}", warning_name(*w).replace('_', "-")))
        .collect();
    if s.rebuildable {
        tags.push("rebuildable".into());
    }
    let tags = if tags.is_empty() {
        String::new()
    } else {
        format!("  {}", tags.join(" "))
    };
    let tags = match s.known {
        Some(k) => format!("{tags}  {}", k.shown_label()),
        None => tags,
    };
    let mark = if s.warnings.is_empty() { ' ' } else { '!' };
    out.push_str(&format!(
        "{indent}{:>8}  {:>9}  {mark} {}{tags}\n",
        human(s.size),
        age(s.idle_days),
        display_path(&s.path, home),
    ));
    if explain {
        let note = if depth == 0 {
            ""
        } else {
            ", inside the item above and already counted in its size"
        };
        out.push_str(&format!(
            "{indent}          score {:.0} = size x (1 + {} idle days / 30){note}\n",
            s.score(),
            s.idle_days,
        ));
    }
}

fn warning_name(w: Warning) -> &'static str {
    match w {
        Warning::UnsavedRepo => "unsaved_repo",
        Warning::LibraryBundle => "library_bundle",
        Warning::RecentlyUsed => "recently_used",
    }
}

fn json_document(
    found: &Suggestions,
    skipped: &[Skipped],
    explain: bool,
    snapshots: Option<(LocalSnapshots, i64)>,
) -> Value {
    let mut doc = json!({
        "total": found.total,
        "items": found.items.iter().map(|s| json_item(s, explain)).collect::<Vec<_>>(),
    });
    if let Some((s, now)) = snapshots {
        doc["local_snapshots"] = json!({"count": s.count, "oldest_days": s.oldest_days(now)});
    }
    if explain {
        doc["skipped"] = skipped.iter().map(json_skipped).collect();
    }
    doc
}

fn json_skipped(k: &Skipped) -> Value {
    let (reason, other) = match &k.reason {
        SkipReason::Unreadable => ("unreadable", None),
        SkipReason::Protected => ("protected", None),
        SkipReason::DefersToChild(p) => ("defers_to_child", Some(p)),
        SkipReason::UsedRecentlyAndHoldsOlder => ("used_recently_and_holds_older", None),
        SkipReason::ContainsPick(p) => ("contains_pick", Some(p)),
        SkipReason::NestedFull(p) => ("nested_full", Some(p)),
        SkipReason::BeyondLimit => ("beyond_limit", None),
    };
    let mut item = json!({
        "path": k.path.to_string_lossy(),
        "size": k.size,
        "reason": reason,
    });
    if let Some(p) = other {
        item["related_path"] = json!(p.to_string_lossy());
    }
    item
}

fn json_item(s: &Suggestion, explain: bool) -> Value {
    let mut item = json!({
        "path": s.path.to_string_lossy(),
        "kind": match s.kind {
            Kind::Dir => "dir",
            Kind::File => "file",
        },
        "size": s.size,
        "idle_days": s.idle_days,
        "rebuildable": s.rebuildable,
        "warnings": s.warnings.iter().map(|w| warning_name(*w)).collect::<Vec<_>>(),
        "nested": s.nested.iter().map(|n| json_item(n, explain)).collect::<Vec<_>>(),
    });
    if s.path.to_str().is_none() {
        item["path_bytes_hex"] = Value::String(
            s.path
                .as_os_str()
                .as_bytes()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect(),
        );
    }
    if let Some(k) = s.known {
        item["known"] = json!({"label": k.label, "hint": k.hint});
    }
    if explain {
        item["score"] = json!(s.score().round());
    }
    item
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::app::tests::fixture;
    use attic_core::inventory::full_scan;
    use attic_core::suggestions::known_junk;
    use std::ffi::OsStr;
    use std::path::PathBuf;

    fn opts(format: Format) -> Options {
        Options {
            format,
            explain: false,
            limit: 20,
        }
    }

    fn render(f: &crate::tui::app::tests::Fixture, o: Options) -> String {
        let paths = f.ctx.paths.clone();
        let mut out = Vec::new();
        print(
            &f.store, &f.ctx.cfg, &paths, f.ctx.now, &f.probe, o, &mut out,
        )
        .unwrap();
        String::from_utf8(out).unwrap()
    }

    fn item(path: &str, size: u64) -> Suggestion {
        Suggestion {
            path: PathBuf::from(path),
            kind: Kind::Dir,
            size,
            idle_days: 90,
            rebuildable: false,
            known: None,
            warnings: Vec::new(),
            nested: Vec::new(),
        }
    }

    #[test]
    fn a_known_folder_shows_its_label_in_text_and_json() {
        let mut s = item("/h/Library/Developer/Xcode/DerivedData", 9_000);
        s.known = known_junk(&s.path, std::path::Path::new("/h"));
        s.rebuildable = true;
        let found = Suggestions {
            total: 9_000,
            items: vec![s],
        };
        let line = text(&found, &[], std::path::Path::new("/h"), false, None);
        assert!(
            line.contains("rebuildable  Xcode build output (beta)\n"),
            "{line}"
        );
        let doc = json_document(&found, &[], false, None);
        assert_eq!(doc["items"][0]["known"]["label"], "Xcode build output");
        assert_eq!(doc["items"][0]["known"]["hint"], "Xcode builds it again.");
        let plain = json_document(
            &Suggestions {
                total: 1,
                items: vec![item("/h/x", 1)],
            },
            &[],
            false,
            None,
        );
        assert!(plain["items"][0].get("known").is_none());
    }

    #[test]
    fn flags_become_options() {
        let o = Options::from_flags(true, false, 7);
        assert_eq!((o.format, o.explain, o.limit), (Format::Json, false, 7));
        let o = Options::from_flags(false, true, 20);
        assert_eq!((o.format, o.explain, o.limit), (Format::Text, true, 20));
    }

    #[test]
    fn text_lists_the_biggest_first_and_ends_with_the_total() {
        let f = fixture();
        let out = render(&f, opts(Format::Text));
        let a = out.find("old/a.bin").expect(&out);
        let b = out.find("fresh/b.bin").expect(&out);
        assert!(a < b, "{out}");
        assert!(out.lines().next().unwrap().contains("years"), "{out}");
        assert!(
            out.lines().last().unwrap().starts_with("Could free "),
            "{out}"
        );
    }

    #[test]
    fn a_recently_used_item_carries_its_warning_in_both_formats() {
        let f = fixture();
        let text = render(&f, opts(Format::Text));
        let line = text.lines().find(|l| l.contains("fresh/b.bin")).unwrap();
        assert!(line.contains("!recently-used"), "{line}");
        let json: Value = serde_json::from_str(&render(&f, opts(Format::Json))).unwrap();
        let b = json["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["path"].as_str().unwrap().ends_with("fresh/b.bin"))
            .unwrap();
        assert_eq!(b["warnings"], json!(["recently_used"]));
        assert_eq!(b["kind"], "file");
    }

    #[test]
    fn json_names_every_warning_and_keeps_nested_items_out_of_the_total() {
        let mut parent = item("/h/repo", 1_000);
        parent.warnings = vec![Warning::UnsavedRepo, Warning::LibraryBundle];
        parent.rebuildable = true;
        parent.nested = vec![item("/h/repo/target", 400)];
        let found = Suggestions {
            total: 1_000,
            items: vec![parent],
        };
        let doc = json_document(&found, &[], false, None);
        assert!(doc.get("local_snapshots").is_none());
        assert_eq!(doc["total"], 1_000);
        let top = &doc["items"][0];
        assert_eq!(top["warnings"], json!(["unsaved_repo", "library_bundle"]));
        assert_eq!(top["rebuildable"], true);
        assert_eq!(top["nested"][0]["path"], "/h/repo/target");
        assert_eq!(top["nested"][0]["size"], 400);
        let line = text(&found, &[], std::path::Path::new("/h"), false, None);
        // The `!` has its own column before the path, so a long path that
        // wraps on a narrow terminal cannot push the warning out of sight.
        let first = line.lines().next().unwrap();
        assert!(first.contains("  ! ~/repo  "), "{first}");
        let nested = line.lines().nth(1).unwrap();
        assert!(!nested.contains('!'), "{nested}");
        assert!(
            line.contains("!unsaved-repo !library-bundle rebuildable"),
            "{line}"
        );
        assert!(
            line.lines().nth(1).unwrap().starts_with("     400 B"),
            "nested is indented: {line}"
        );
        assert!(line.ends_with("Could free 1 kB\n"), "{line}");
    }

    fn snapshots() -> LocalSnapshots {
        LocalSnapshots {
            count: 2,
            oldest: 1_000,
        }
    }

    #[test]
    fn text_says_when_local_snapshots_may_hold_the_space() {
        let mut f = fixture();
        let plain = render(&f, opts(Format::Text));
        assert!(!plain.contains("Time Machine"), "{plain}");
        f.probe.snapshots = Some(LocalSnapshots {
            oldest: f.ctx.now - 3 * 86_400,
            ..snapshots()
        });
        let out = render(&f, opts(Format::Text));
        let lines: Vec<&str> = out.lines().collect();
        let free = lines
            .iter()
            .position(|l| l.starts_with("Could free "))
            .unwrap();
        assert!(
            lines[free + 1].starts_with("2 local Time Machine snapshots, the oldest 3 days old."),
            "{out}"
        );
    }

    #[test]
    fn json_has_local_snapshots_only_when_there_are_some() {
        let mut f = fixture();
        let none: Value = serde_json::from_str(&render(&f, opts(Format::Json))).unwrap();
        assert!(none.get("local_snapshots").is_none(), "{none}");
        f.probe.snapshots = Some(LocalSnapshots {
            oldest: f.ctx.now - 3 * 86_400 - 60,
            ..snapshots()
        });
        let some: Value = serde_json::from_str(&render(&f, opts(Format::Json))).unwrap();
        assert_eq!(
            some["local_snapshots"],
            json!({"count": 2, "oldest_days": 3})
        );
    }

    #[test]
    fn a_path_that_is_not_utf8_gets_its_bytes_and_valid_json() {
        let bad = PathBuf::from(OsStr::from_bytes(b"/h/caf\xe9"));
        let mut s = item("/x", 1);
        s.path = bad;
        let doc = json_document(
            &Suggestions {
                total: 1,
                items: vec![s],
            },
            &[],
            false,
            None,
        )
        .to_string();
        let back: Value = serde_json::from_str(&doc).unwrap();
        assert_eq!(back["items"][0]["path_bytes_hex"], "2f682f636166e9");
    }

    #[test]
    fn explain_adds_the_score_and_marks_nested_items() {
        let f = fixture();
        let o = Options {
            explain: true,
            ..opts(Format::Text)
        };
        let out = render(&f, o);
        assert!(out.contains("score "), "{out}");
        assert!(out.contains("size x (1 + "), "{out}");
        let o = Options {
            explain: true,
            ..opts(Format::Json)
        };
        let json: Value = serde_json::from_str(&render(&f, o)).unwrap();
        assert!(json["items"][0]["score"].as_f64().unwrap() > 0.0);
    }

    #[test]
    fn explain_lists_what_was_left_out_and_why() {
        let f = fixture();
        let o = Options {
            explain: true,
            ..opts(Format::Text)
        };
        let out = render(&f, o);
        let (_, skipped) = out.split_once("\nNot suggested:\n").expect(&out);
        // old/ is 99% a.bin, so it defers to it.
        assert!(
            skipped.contains("~/old") && skipped.contains("most of it is ~/old/a.bin"),
            "{out}"
        );
        // Without --explain there is no such section.
        assert!(!render(&f, opts(Format::Text)).contains("Not suggested"));
    }

    #[test]
    fn explain_json_carries_the_skipped_candidates_with_a_reason() {
        let f = fixture();
        let o = Options {
            explain: true,
            ..opts(Format::Json)
        };
        let json: Value = serde_json::from_str(&render(&f, o)).unwrap();
        let old = json["skipped"]
            .as_array()
            .unwrap()
            .iter()
            .find(|k| k["path"].as_str().unwrap().ends_with("/old"))
            .unwrap();
        assert_eq!(old["reason"], "defers_to_child");
        assert!(old["related_path"].as_str().unwrap().ends_with("old/a.bin"));
        let plain: Value = serde_json::from_str(&render(&f, opts(Format::Json))).unwrap();
        assert!(plain.get("skipped").is_none());
    }

    #[test]
    fn more_than_ten_left_out_are_summarized() {
        let skipped: Vec<Skipped> = (0..13)
            .map(|i| Skipped {
                path: PathBuf::from(format!("/h/p{i}")),
                size: 1_000 - i,
                reason: SkipReason::BeyondLimit,
            })
            .collect();
        let mut out = String::new();
        skipped_lines(&mut out, &skipped, std::path::Path::new("/h"));
        assert_eq!(out.lines().count(), 1 + 1 + 10 + 1, "{out}");
        assert!(out.ends_with("  and 3 smaller\n"), "{out}");
    }

    #[test]
    fn nothing_big_enough_says_so() {
        let f = fixture();
        let paths = f.ctx.paths.clone();
        let mut out = Vec::new();
        print(
            &f.store,
            &Config::default(),
            &paths,
            f.ctx.now,
            &f.probe,
            opts(Format::Text),
            &mut out,
        )
        .unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "Nothing to suggest.\n");
    }

    #[test]
    fn a_missing_database_is_an_error_and_is_not_created() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::from_home(dir.path());
        let mut out = Vec::new();
        let err = run(
            &paths,
            0,
            &attic_core::suggestions::NoProbe,
            opts(Format::Text),
            &mut out,
        )
        .unwrap_err();
        assert!(err.to_string().contains("attic status"), "{err}");
        assert!(!paths.db.exists());
        assert!(out.is_empty());
    }

    #[test]
    fn a_database_without_a_finished_scan_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::from_home(dir.path());
        drop(Store::open(&paths.db).unwrap());
        let mut out = Vec::new();
        let err = run(
            &paths,
            0,
            &attic_core::suggestions::NoProbe,
            opts(Format::Json),
            &mut out,
        )
        .unwrap_err();
        assert!(err.to_string().contains("no scan has finished"), "{err}");
        assert!(out.is_empty());
    }

    #[test]
    fn printing_leaves_the_database_as_it_was() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().canonicalize().unwrap().join("home");
        std::fs::create_dir_all(home.join("a")).unwrap();
        std::fs::write(home.join("a/f.bin"), vec![1u8; 50_000]).unwrap();
        let paths = Paths::from_home(&home);
        let cfg = Config::default();
        let mut store = Store::open(&paths.db).unwrap();
        full_scan(&mut store, std::slice::from_ref(&home), &cfg, &mut |_| {}).unwrap();
        let (entries, activity) = (store.count().unwrap(), store.activity().unwrap());
        drop(store);

        let mut out = Vec::new();
        run(
            &paths,
            0,
            &attic_core::suggestions::NoProbe,
            opts(Format::Text),
            &mut out,
        )
        .unwrap();

        let store = Store::open(&paths.db).unwrap();
        assert_eq!(store.count().unwrap(), entries);
        assert_eq!(store.activity().unwrap(), activity);
    }

    #[test]
    fn a_closed_pipe_is_not_an_error() {
        struct Closed;
        impl Write for Closed {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                Err(ErrorKind::BrokenPipe.into())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let f = fixture();
        let paths = f.ctx.paths.clone();
        print(
            &f.store,
            &f.ctx.cfg,
            &paths,
            f.ctx.now,
            &f.probe,
            opts(Format::Text),
            &mut Closed,
        )
        .unwrap();
    }
}
