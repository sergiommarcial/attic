//! Times the store's subtree writes, which move every ancestor's totals.
//!
//! `store list` prints the scenarios, `store build ROOT` does nothing (the
//! store lives in memory, so there is no tree to write), and
//! `store run ROOT SCENARIO` prints `rows wall_ms cpu_ms`.

use std::path::{Path, PathBuf};

use attic_bench::api::{Entry, Flags, Kind, Store};
use attic_bench::{Scenario, measure, print_list};

const SCENARIOS: &[Scenario] = &[
    Scenario {
        kind: "typical",
        name: "project",
        what: "rewrite a project of 3k entries, 12 levels down, 20 times",
    },
    Scenario {
        kind: "typical",
        name: "absent",
        what: "remove and replace a path the store does not hold, 20k times",
    },
    Scenario {
        kind: "stress",
        name: "wide",
        what: "rewrite one folder of 100k files, 3 times",
    },
];

const FILE_SIZE: u64 = 1_000;
/// Folders above the rewritten one, so every write has this many totals to move.
const DEPTH: usize = 12;

fn entry(path: PathBuf, kind: Kind, size: u64, files: u64) -> Entry {
    Entry {
        path,
        kind,
        size,
        files,
        small_files: 0,
        small_bytes: 0,
        newest_mtime: 1_000,
        last_used: None,
        flags: Flags::empty(),
    }
}

/// The folders above the rewritten one, as rows.
fn chain() -> (PathBuf, Vec<Entry>) {
    let mut path = PathBuf::from("/h");
    let mut rows = vec![entry(path.clone(), Kind::Dir, 0, 0)];
    for i in 0..DEPTH {
        path = path.join(format!("a{i}"));
        rows.push(entry(path.clone(), Kind::Dir, 0, 0));
    }
    (path, rows)
}

/// A folder with `dirs` subfolders of `per` files each (`dirs` = 1 and the
/// files directly in it when `flat`), totals filled in, root first.
fn project(root: &Path, dirs: usize, per: usize, flat: bool) -> Vec<Entry> {
    let mut rows = Vec::with_capacity(1 + dirs * (per + 1));
    let total_files = (dirs * per) as u64;
    rows.push(entry(
        root.to_path_buf(),
        Kind::Dir,
        total_files * FILE_SIZE,
        total_files,
    ));
    for d in 0..dirs {
        let folder = if flat {
            root.to_path_buf()
        } else {
            let folder = root.join(format!("d{d}"));
            rows.push(entry(
                folder.clone(),
                Kind::Dir,
                per as u64 * FILE_SIZE,
                per as u64,
            ));
            folder
        };
        for f in 0..per {
            rows.push(entry(
                folder.join(format!("f{d}_{f}.dat")),
                Kind::File,
                FILE_SIZE,
                1,
            ));
        }
    }
    rows
}

fn seeded() -> (Store, PathBuf) {
    let mut store = Store::open_in_memory().expect("open store");
    let (parent, rows) = chain();
    for row in &rows {
        store
            .transaction(|tx| tx.put_entry(row))
            .expect("write chain");
    }
    (store, parent)
}

fn rewrite(dirs: usize, per: usize, flat: bool, times: usize) -> u64 {
    let (mut store, parent) = seeded();
    let root = parent.join("proj");
    let rows = project(&root, dirs, per, flat);
    for _ in 0..times {
        store.replace_subtree(&root, &rows).expect("replace");
        store
            .transaction(|tx| tx.put_entry(&rows[0]))
            .expect("put root");
    }
    store.remove_subtree(&root).expect("remove");
    store.count().expect("count")
}

fn absent(times: usize) -> u64 {
    let (mut store, parent) = seeded();
    let gone = parent.join("gone");
    for _ in 0..times {
        store.remove_subtree(&gone).expect("remove");
        store.replace_subtree(&gone, &[]).expect("replace");
    }
    store.count().expect("count")
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("list") => print_list(SCENARIOS),
        Some("build") => {
            std::fs::create_dir_all(&args[2]).expect("create folder");
        }
        Some("run") => match args[3].as_str() {
            "project" => measure(|| rewrite(300, 10, false, 20)),
            "absent" => measure(|| absent(20_000)),
            "wide" => measure(|| rewrite(1, 100_000, true, 3)),
            other => panic!("unknown scenario {other}"),
        },
        _ => eprintln!("usage: store list | build ROOT | run ROOT SCENARIO"),
    }
}
