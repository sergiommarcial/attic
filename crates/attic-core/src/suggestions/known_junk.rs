//! A table of well-known cache and build folders (ADR-012). A path is
//! looked up by name only: no disk access, no probe, and it never runs the
//! tool the folder belongs to.

use std::path::Path;

/// Whether the table's labels and hints are still marked beta: they may
/// change in a minor release. Setting this to `false` ends it everywhere
/// (CLAUDE.md has the rule).
pub const BETA: bool = true;

/// What a known folder is, in words a person recognizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnownJunk {
    /// What it is, such as "Xcode build output".
    pub label: &'static str,
    /// What to know before cleaning it, or the tool's own command for it.
    pub hint: &'static str,
    /// Whether its tool makes it again when needed.
    pub rebuildable: bool,
}

impl KnownJunk {
    /// The label as a screen shows it: with `(beta)` while [`BETA`] is set.
    pub fn shown_label(&self) -> String {
        if BETA {
            format!("{} (beta)", self.label)
        } else {
            self.label.to_string()
        }
    }
}

struct Entry {
    /// Under the home folder, with `/` between parts.
    under_home: &'static str,
    junk: KnownJunk,
}

const fn entry(
    under_home: &'static str,
    label: &'static str,
    hint: &'static str,
    rebuildable: bool,
) -> Entry {
    Entry {
        under_home,
        junk: KnownJunk {
            label,
            hint,
            rebuildable,
        },
    }
}

const TABLE: [Entry; 14] = [
    entry(
        "Library/Developer/Xcode/DerivedData",
        "Xcode build output",
        "Xcode builds it again.",
        true,
    ),
    entry(
        "Library/Developer/Xcode/iOS DeviceSupport",
        "Xcode device support files",
        "Xcode fetches them again from a device.",
        true,
    ),
    entry(
        "Library/Developer/CoreSimulator/Caches",
        "Simulator caches",
        "The simulator makes them again.",
        true,
    ),
    entry(
        "Library/Developer/CoreSimulator/Devices",
        "iOS simulators",
        "Holds each simulated device's apps and data. `xcrun simctl delete unavailable` removes only unused ones.",
        false,
    ),
    entry(
        ".cargo/registry",
        "Cargo downloads",
        "Cargo downloads them again.",
        true,
    ),
    entry(
        ".cargo/git",
        "Cargo downloads",
        "Cargo downloads them again.",
        true,
    ),
    entry(
        ".npm/_cacache",
        "npm cache",
        "`npm cache clean --force` clears it.",
        true,
    ),
    entry(
        ".gradle/caches",
        "Gradle caches",
        "Gradle downloads them again.",
        true,
    ),
    entry(
        ".m2/repository",
        "Maven downloads",
        "Maven downloads them again.",
        true,
    ),
    entry(
        "Library/Caches/Homebrew",
        "Homebrew downloads",
        "`brew cleanup` clears it.",
        true,
    ),
    entry(
        "Library/Caches/CocoaPods",
        "CocoaPods cache",
        "`pod cache clean --all` clears it.",
        true,
    ),
    entry(
        "Library/Caches/pip",
        "pip cache",
        "`pip cache purge` clears it.",
        true,
    ),
    entry(
        ".cache/pip",
        "pip cache",
        "`pip cache purge` clears it.",
        true,
    ),
    entry(".cache/uv", "uv cache", "`uv cache clean` clears it.", true),
];

/// What `path` is when it is, or is inside, a folder in the table. The path
/// must sit under `home`: another folder with the same ending is not it.
pub fn known_junk(path: &Path, home: &Path) -> Option<KnownJunk> {
    let below = path.strip_prefix(home).ok()?;
    TABLE
        .iter()
        .find(|e| below.starts_with(e.under_home))
        .map(|e| e.junk)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home() -> &'static Path {
        Path::new("/Users/me")
    }

    #[test]
    fn a_known_folder_and_anything_inside_it_gets_its_label() {
        let dd = Path::new("/Users/me/Library/Developer/Xcode/DerivedData");
        let found = known_junk(dd, home()).unwrap();
        assert_eq!(found.label, "Xcode build output");
        assert!(found.rebuildable);
        let inside = dd.join("MyApp-abc/Build");
        assert_eq!(known_junk(&inside, home()), Some(found));
    }

    #[test]
    fn the_catalog_covers_the_named_tools() {
        for (under, label) in [
            (
                "Library/Developer/Xcode/iOS DeviceSupport/17.0",
                "Xcode device support files",
            ),
            ("Library/Developer/CoreSimulator/Caches", "Simulator caches"),
            (".cargo/registry/cache", "Cargo downloads"),
            (".cargo/git/db", "Cargo downloads"),
            (".npm/_cacache", "npm cache"),
            (".gradle/caches/modules-2", "Gradle caches"),
            (".m2/repository", "Maven downloads"),
            ("Library/Caches/Homebrew/downloads", "Homebrew downloads"),
            ("Library/Caches/CocoaPods", "CocoaPods cache"),
            ("Library/Caches/pip", "pip cache"),
            (".cache/pip", "pip cache"),
            (".cache/uv", "uv cache"),
        ] {
            let path = home().join(under);
            assert_eq!(
                known_junk(&path, home()).map(|k| k.label),
                Some(label),
                "{under}"
            );
        }
    }

    #[test]
    fn simulators_are_labelled_but_not_called_rebuildable() {
        let sims = home().join("Library/Developer/CoreSimulator/Devices/ABC");
        let found = known_junk(&sims, home()).unwrap();
        assert_eq!(found.label, "iOS simulators");
        assert!(!found.rebuildable);
        assert!(found.hint.contains("xcrun simctl delete unavailable"));
    }

    #[test]
    fn the_shown_label_carries_the_beta_marker_while_the_table_is_beta() {
        let found = known_junk(&home().join(".cargo/registry"), home()).unwrap();
        const { assert!(BETA, "ending beta is a deliberate edit, see CLAUDE.md") };
        assert_eq!(found.shown_label(), "Cargo downloads (beta)");
        assert_eq!(found.label, "Cargo downloads", "the data stays plain");
    }

    #[test]
    fn a_lookalike_or_a_path_outside_home_is_not_known() {
        // Matches whole path parts, not a string prefix.
        assert_eq!(
            known_junk(&home().join(".cargo/registry-old"), home()),
            None
        );
        assert_eq!(known_junk(&home().join(".cargo"), home()), None);
        assert_eq!(
            known_junk(&home().join("Library/Developer/Xcode"), home()),
            None
        );
        // The same ending somewhere else is not the tool's folder.
        assert_eq!(known_junk(Path::new("/srv/.cargo/registry"), home()), None);
        assert_eq!(
            known_junk(Path::new("/Users/other/.cargo/registry"), home()),
            None
        );
        assert_eq!(known_junk(home(), home()), None);
    }
}
