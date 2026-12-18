//! `attic suggest`: the suggestion list, printed, without the terminal app.

use std::io::{ErrorKind, Write};
use std::os::unix::ffi::OsStrExt;

use attic_core::inventory::{Kind, Store};
use attic_core::kernel::{AtticError, Config, Paths, Result, age, human, load_config, roots};
use attic_core::suggestions::{Probe, Suggestion, Suggestions, Warning, suggest};
use serde_json::{Value, json};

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
    /// Add each item's rank score and how it relates to the others.
    pub explain: bool,
    /// The most top-level items to list.
    pub limit: usize,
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
    let found = suggest(&candidates, &paths.home, &roots, now, probe, opts.limit);
    let text = match opts.format {
        Format::Text => text(&found, &paths.home, opts.explain),
        Format::Json => format!("{}\n", json_document(&found, opts.explain)),
    };
    match out.write_all(text.as_bytes()) {
        // `attic suggest | head` closes the pipe early; that is not a failure.
        Err(e) if e.kind() == ErrorKind::BrokenPipe => Ok(()),
        other => other.map_err(|e| AtticError::io("standard output", e)),
    }
}

fn text(found: &Suggestions, home: &std::path::Path, explain: bool) -> String {
    if found.items.is_empty() {
        return "Nothing to suggest.\n".into();
    }
    let mut out = String::new();
    for item in &found.items {
        text_line(&mut out, item, home, 0, explain);
        for nested in &item.nested {
            text_line(&mut out, nested, home, 1, explain);
        }
    }
    out.push_str(&format!("Could free {}\n", human(found.total)));
    out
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
    out.push_str(&format!(
        "{indent}{:>8}  {:>9}  {}{tags}\n",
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

fn json_document(found: &Suggestions, explain: bool) -> Value {
    json!({
        "total": found.total,
        "items": found.items.iter().map(|s| json_item(s, explain)).collect::<Vec<_>>(),
    })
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
            warnings: Vec::new(),
            nested: Vec::new(),
        }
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
        let doc = json_document(&found, false);
        assert_eq!(doc["total"], 1_000);
        let top = &doc["items"][0];
        assert_eq!(top["warnings"], json!(["unsaved_repo", "library_bundle"]));
        assert_eq!(top["rebuildable"], true);
        assert_eq!(top["nested"][0]["path"], "/h/repo/target");
        assert_eq!(top["nested"][0]["size"], 400);
        let line = text(&found, std::path::Path::new("/h"), false);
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
            false,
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
