//! Times `suggest` on synthetic candidate lists held in memory.
//!
//! `suggest list` prints the scenarios, `suggest build ROOT` does nothing
//! (there is no tree to write), and `suggest run ROOT SCENARIO` prints
//! `picked wall_ms cpu_ms`.

use std::path::{Path, PathBuf};

use attic_bench::api::{Entry, Flags, Kind, NoProbe, suggest};
use attic_bench::{Scenario, measure, print_list};

const SCENARIOS: &[Scenario] = &[
    Scenario {
        kind: "typical",
        name: "home",
        what: "pick from 600 candidates in a home-like tree, 200 times",
    },
    Scenario {
        kind: "typical",
        name: "nothing",
        what: "600 candidates, none pickable (all unreadable), 200 times",
    },
    Scenario {
        kind: "stress",
        name: "wide",
        what: "pick from 100k candidates in one folder, 3 times",
    },
    Scenario {
        kind: "stress",
        name: "many",
        what: "pick from 30k candidates in 10k folders, 5 times",
    },
];

const DAY: i64 = 86_400;
const NOW: i64 = 20_000 * DAY;
const LIMIT: usize = 20;

/// A small deterministic generator, so both versions see the same list.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }
}

fn entry(path: PathBuf, kind: Kind, size: u64, idle_days: i64, flags: Flags) -> Entry {
    Entry {
        path,
        kind,
        size,
        files: 1,
        small_files: 0,
        small_bytes: 0,
        newest_mtime: NOW - idle_days * DAY,
        last_used: None,
        flags,
    }
}

/// `folders` folders under `/h`, each holding `files` files, with the
/// folders' own rows summing their files.
fn candidates(folders: usize, files: usize, flags: Flags) -> Vec<Entry> {
    let mut rng = Lcg(7);
    let mut rows = Vec::with_capacity(folders * (files + 1));
    for d in 0..folders {
        let folder = Path::new("/h").join(format!("top{}/d{d}", d % 40));
        let mut total = 0;
        let mut file_rows = Vec::with_capacity(files);
        for f in 0..files {
            let size = 500_000_000 + rng.next() % 4_000_000_000;
            total += size;
            let idle = (rng.next() % 900) as i64;
            file_rows.push(entry(
                folder.join(format!("f{f}.bin")),
                Kind::File,
                size,
                idle,
                flags,
            ));
        }
        rows.push(entry(
            folder,
            Kind::Dir,
            total,
            (rng.next() % 900) as i64,
            flags,
        ));
        rows.extend(file_rows);
    }
    rows
}

fn run(entries: &[Entry], times: usize) -> usize {
    let home = Path::new("/h");
    (0..times)
        .map(|_| {
            suggest(entries, home, &[], NOW, &NoProbe, LIMIT)
                .items
                .len()
        })
        .sum()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("list") => print_list(SCENARIOS),
        Some("build") => {
            std::fs::create_dir_all(&args[2]).expect("create folder");
        }
        Some("run") => match args[3].as_str() {
            "home" => {
                let rows = candidates(100, 5, Flags::empty());
                measure(|| run(&rows, 200));
            }
            "nothing" => {
                let rows = candidates(100, 5, Flags::UNREADABLE);
                measure(|| run(&rows, 200));
            }
            "wide" => {
                let rows = candidates(1, 100_000, Flags::empty());
                measure(|| run(&rows, 3));
            }
            "many" => {
                let rows = candidates(10_000, 2, Flags::empty());
                measure(|| run(&rows, 5));
            }
            other => panic!("unknown scenario {other}"),
        },
        _ => eprintln!("usage: suggest list | build ROOT | run ROOT SCENARIO"),
    }
}
