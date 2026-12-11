//! Keeps `attic-core` split into domain contexts (ADR-007): each context is a
//! folder under `src/` with one public entry (`mod.rs`), and contexts use
//! each other's entries only along the arrows below. The same arrows are
//! drawn in `docs/diagrams/contexts/overview.md`, and a test compares them.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

const CONTEXTS: [&str; 7] = [
    "alerts",
    "cleanup",
    "inventory",
    "kernel",
    "service",
    "suggestions",
    "watching",
];

/// Who may use whose public entry. Every context may use `kernel`.
const ALLOWED: [(&str, &[&str]); 7] = [
    ("alerts", &["kernel"]),
    ("cleanup", &["inventory", "kernel", "suggestions"]),
    ("inventory", &["kernel"]),
    ("kernel", &[]),
    (
        "service",
        &["alerts", "inventory", "kernel", "suggestions", "watching"],
    ),
    ("suggestions", &["inventory", "kernel"]),
    ("watching", &["inventory", "kernel"]),
];

/// A source file: its path under `src/` (with `/`) and its text.
type Tree = Vec<(String, String)>;

type Graph = BTreeMap<String, BTreeSet<String>>;

fn allowed() -> Graph {
    ALLOWED
        .iter()
        .map(|(c, to)| {
            (
                (*c).to_string(),
                to.iter().map(|t| (*t).to_string()).collect(),
            )
        })
        .collect()
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read_tree() -> Tree {
    fn walk(dir: &Path, base: &Path, out: &mut Tree) {
        let mut entries: Vec<_> = fs::read_dir(dir)
            .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
            .map(|e| e.unwrap().path())
            .collect();
        entries.sort();
        for path in entries {
            if path.is_dir() {
                walk(&path, base, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let rel = path.strip_prefix(base).unwrap();
                out.push((
                    rel.to_string_lossy().replace('\\', "/"),
                    fs::read_to_string(&path).unwrap(),
                ));
            }
        }
    }
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut out = Vec::new();
    walk(&src, &src, &mut out);
    out
}

fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn ident_at(s: &str) -> &str {
    let end = s.find(|c: char| !is_ident_char(c)).unwrap_or(s.len());
    &s[..end]
}

/// The first segment of each top-level item in a `{a, b::c}` group, when it
/// is a lowercase name followed by `::` (a module, not a type or function).
fn inner_modules_in_group(group: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut depth = 0;
    let mut at_item_start = true;
    let mut rest = group;
    while let Some(c) = rest.chars().next() {
        match c {
            '{' => depth += 1,
            '}' if depth == 0 => break,
            '}' => depth -= 1,
            ',' if depth == 0 => at_item_start = true,
            c if c.is_whitespace() => {}
            _ if at_item_start && depth == 0 => {
                at_item_start = false;
                let name = ident_at(rest);
                if name.starts_with(|c: char| c.is_lowercase())
                    && rest[name.len()..].starts_with("::")
                {
                    found.push(name.to_string());
                }
            }
            _ => {}
        }
        rest = &rest[c.len_utf8()..];
    }
    found
}

/// The lines of `source` that are not comments.
fn code_lines(source: &str) -> String {
    source
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

struct Findings {
    violations: Vec<String>,
    /// Which contexts each context uses, from the code.
    uses: Graph,
}

/// Reads every `crate::` path in `tree`.
fn analyse(tree: &Tree) -> Findings {
    let mut violations = Vec::new();
    let mut uses: Graph = BTreeMap::new();
    for (file, source) in tree {
        if file == "lib.rs" {
            continue;
        }
        let Some((own, rest_of_path)) = file.split_once('/') else {
            violations.push(format!("{file}: not inside a context folder"));
            continue;
        };
        if !CONTEXTS.contains(&own) {
            violations.push(format!("{file}: `{own}` is not a known context"));
            continue;
        }
        let code = code_lines(source);
        if rest_of_path == "mod.rs"
            && ["pub mod ", "pub(crate) mod ", "pub(super) mod "]
                .iter()
                .any(|exposure| code.contains(exposure))
        {
            violations.push(format!(
                "{file}: the entry exposes an inner file with `pub mod`; use `mod` and `pub use`"
            ));
        }
        if code.contains("#[path") {
            violations.push(format!("{file}: `#[path]` hides what it imports"));
        }
        if code.contains("super::super::") {
            violations.push(format!(
                "{file}: `super::super::` can reach another context without a `crate::` path"
            ));
        }
        let mut offset = 0;
        while let Some(i) = source[offset..].find("crate::") {
            let at = offset + i;
            offset = at + "crate::".len();
            if source[..at].ends_with(is_ident_char) {
                continue;
            }
            let rest = &source[offset..];
            let name = ident_at(rest);
            if rest.starts_with('{') || name.starts_with(|c: char| c.is_uppercase()) {
                let shown = if name.is_empty() { "{..}" } else { name };
                violations.push(format!(
                    "{file}: `crate::{shown}` bypasses the contexts; import from a context entry"
                ));
                continue;
            }
            if !CONTEXTS.contains(&name) {
                violations.push(format!("{file}: `crate::{name}` is not a context"));
                continue;
            }
            if name == own {
                continue;
            }
            uses.entry(own.to_string())
                .or_default()
                .insert(name.to_string());
            let Some(path) = rest[name.len()..].strip_prefix("::") else {
                continue;
            };
            let inner = if let Some(group) = path.strip_prefix('{') {
                inner_modules_in_group(group).into_iter().next()
            } else {
                let seg = ident_at(path);
                (seg.starts_with(|c: char| c.is_lowercase()) && path[seg.len()..].starts_with("::"))
                    .then(|| seg.to_string())
            };
            if let Some(inner) = inner {
                violations.push(format!(
                    "{file}: `crate::{name}::{inner}` reaches into another context's inner file"
                ));
            }
        }
    }
    let permitted = allowed();
    for (own, used) in &uses {
        for target in used {
            if !permitted.get(own).is_some_and(|p| p.contains(target)) {
                violations.push(format!("{own} -> {target}: not in the allowed map"));
            }
        }
    }
    Findings { violations, uses }
}

/// A cycle in `graph`, as a path of names, if there is one.
fn find_cycle(graph: &Graph) -> Option<Vec<String>> {
    fn visit(
        node: &str,
        graph: &Graph,
        stack: &mut Vec<String>,
        done: &mut BTreeSet<String>,
    ) -> Option<Vec<String>> {
        if let Some(pos) = stack.iter().position(|n| n == node) {
            let mut cycle = stack[pos..].to_vec();
            cycle.push(node.to_string());
            return Some(cycle);
        }
        if done.contains(node) {
            return None;
        }
        stack.push(node.to_string());
        for next in graph.get(node).into_iter().flatten() {
            if let Some(c) = visit(next, graph, stack, done) {
                return Some(c);
            }
        }
        stack.pop();
        done.insert(node.to_string());
        None
    }
    let mut done = BTreeSet::new();
    graph
        .keys()
        .find_map(|n| visit(n, graph, &mut Vec::new(), &mut done))
}

/// The `a --> b` arrows in the mermaid blocks of a diagram file, leaving out
/// arrows to `kernel`, which the overview lists apart.
fn drawn_arrows(markdown: &str) -> BTreeSet<(String, String)> {
    let mut in_block = false;
    let mut arrows = BTreeSet::new();
    for line in markdown.lines() {
        let line = line.trim();
        if line.starts_with("```mermaid") {
            in_block = true;
        } else if line.starts_with("```") {
            in_block = false;
        } else if in_block && let Some((from, to)) = line.split_once("-->") {
            let (from, to) = (from.trim(), to.trim());
            if to != "kernel" {
                arrows.insert((from.to_string(), to.to_string()));
            }
        }
    }
    arrows
}

#[test]
fn no_context_imports_another_contexts_internals() {
    let found = analyse(&read_tree());
    assert!(
        found.violations.is_empty(),
        "boundary violations:\n{}",
        found.violations.join("\n")
    );
}

#[test]
fn the_context_graph_has_no_cycles() {
    assert_eq!(find_cycle(&allowed()), None, "the allowed map has a cycle");
    let found = analyse(&read_tree());
    assert_eq!(find_cycle(&found.uses), None, "the code has a cycle");
}

#[test]
fn the_allowed_map_matches_the_overview_diagram() {
    let overview = fs::read_to_string(repo_root().join("docs/diagrams/contexts/overview.md"))
        .expect("docs/diagrams/contexts/overview.md");
    let drawn = drawn_arrows(&overview);
    let declared: BTreeSet<(String, String)> = allowed()
        .into_iter()
        .flat_map(|(from, to)| to.into_iter().map(move |t| (from.clone(), t)))
        .filter(|(_, to)| to != "kernel")
        .collect();
    assert_eq!(drawn, declared, "overview.md and ALLOWED disagree");
}

#[test]
fn every_context_has_a_diagram_file() {
    let dir = repo_root().join("docs/diagrams/contexts");
    let missing: Vec<_> = CONTEXTS
        .iter()
        .filter(|c| !dir.join(format!("{c}.md")).is_file())
        .collect();
    assert!(missing.is_empty(), "no diagram file for {missing:?}");
}

#[test]
fn every_diagram_file_is_in_the_index() {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "md") {
                out.push(path);
            }
        }
    }
    let base = repo_root().join("docs/diagrams");
    let index = fs::read_to_string(base.join("README.md")).expect("docs/diagrams/README.md");
    let mut files = Vec::new();
    walk(&base, &mut files);
    let missing: Vec<_> = files
        .iter()
        .map(|f| {
            f.strip_prefix(&base)
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|rel| rel != "README.md" && !index.contains(rel.as_str()))
        .collect();
    assert!(missing.is_empty(), "not in the index: {missing:?}");
}

#[test]
fn every_adr_from_007_has_diagrams_and_domain_documents() {
    let mut problems = Vec::new();
    for entry in fs::read_dir(repo_root().join("docs/adr")).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let number: Option<u32> = name
            .strip_prefix("ADR-")
            .and_then(|n| n.get(..3))
            .and_then(|n| n.parse().ok());
        if number.is_some_and(|n| n >= 7) {
            let text = fs::read_to_string(&path).unwrap();
            for heading in ["## Diagrams", "## Domain documents"] {
                if !text.lines().any(|l| l == heading) {
                    problems.push(format!("{name}: no `{heading}`"));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn the_checker_flags_a_forbidden_import() {
    let tree: Tree = vec![
        ("lib.rs".into(), "pub mod inventory;".into()),
        (
            "inventory/mod.rs".into(),
            "mod store;\npub use store::Store;".into(),
        ),
        (
            "watching/mod.rs".into(),
            "use crate::inventory::store::Store;".into(),
        ),
        (
            "suggestions/mod.rs".into(),
            "use crate::watching::Pending;".into(),
        ),
    ];
    let text = analyse(&tree).violations.join("\n");
    assert!(text.contains("crate::inventory::store"), "{text}");
    assert!(text.contains("suggestions -> watching"), "{text}");
}

#[test]
fn the_checker_flags_flat_files_and_root_imports() {
    let tree: Tree = vec![
        ("store.rs".into(), String::new()),
        ("inventory/scan.rs".into(), "use crate::Config;".into()),
        ("inventory/mod.rs".into(), "pub mod scan;".into()),
    ];
    let text = analyse(&tree).violations.join("\n");
    assert!(text.contains("store.rs: not inside a context"), "{text}");
    assert!(text.contains("crate::Config"), "{text}");
    assert!(text.contains("pub mod"), "{text}");
}

#[test]
fn the_checker_reads_grouped_imports() {
    let tree: Tree = vec![(
        "service/mod.rs".into(),
        "use crate::inventory::{Store, store::Tx};".into(),
    )];
    let text = analyse(&tree).violations.join("\n");
    assert!(text.contains("crate::inventory::store"), "{text}");
}

#[test]
fn the_checker_accepts_entries_and_own_paths() {
    let tree: Tree = vec![
        (
            "service/mod.rs".into(),
            "use crate::inventory::{Store, apply_batch};\nuse crate::kernel::Config;\nuse crate::service::Flow;"
                .into(),
        ),
        (
            "inventory/mod.rs".into(),
            "mod store;\npub use store::Store;".into(),
        ),
    ];
    let found = analyse(&tree);
    assert!(found.violations.is_empty(), "{:?}", found.violations);
}

#[test]
fn a_comment_that_says_pub_mod_is_not_an_exposure() {
    let tree: Tree = vec![(
        "inventory/mod.rs".into(),
        "//! Never write `pub mod store` here.\nmod store;\npub use store::Store;".into(),
    )];
    let found = analyse(&tree);
    assert!(found.violations.is_empty(), "{:?}", found.violations);
}

#[test]
fn a_crate_visible_mod_in_an_entry_is_an_exposure() {
    let tree: Tree = vec![(
        "inventory/mod.rs".into(),
        "pub(crate) mod store;\npub(super) mod scan;".into(),
    )];
    let text = analyse(&tree).violations.join("\n");
    assert!(text.contains("inventory/mod.rs"), "{text}");
}

#[test]
fn a_super_super_reach_into_another_context_is_flagged() {
    let tree: Tree = vec![(
        "service/runner.rs".into(),
        "use super::super::inventory::store::Store;".into(),
    )];
    let text = analyse(&tree).violations.join("\n");
    assert!(text.contains("super::super"), "{text}");
}

#[test]
fn the_checker_finds_a_cycle() {
    let mut graph = Graph::new();
    graph.insert("a".to_string(), BTreeSet::from(["b".to_string()]));
    graph.insert("b".to_string(), BTreeSet::from(["a".to_string()]));
    let cycle = find_cycle(&graph).expect("a cycle");
    assert_eq!(cycle.first(), cycle.last());
}
