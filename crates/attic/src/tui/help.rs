//! What the keys and tags mean, in one place. The footer hint and the `?`
//! legend both read these tables, so a key cannot be added without a line
//! in the legend: a test reads `app.rs` and fails when one is missing.

use std::sync::LazyLock;

/// One key (or a few that do the same thing) and what it does.
pub struct Key {
    /// The key as the legend shows it. Every key `on_key` matches on appears
    /// here, spelled as the legend spells it.
    pub keys: &'static str,
    /// What it does.
    pub does: &'static str,
    /// The short form for the footer hint, when the key belongs there.
    pub footer: Option<&'static str>,
}

/// The keys, in the order the footer and the legend list them.
pub const KEYS: [Key; 10] = [
    Key {
        keys: "↑ ↓  j k",
        does: "move the cursor",
        footer: Some("↑↓ move"),
    },
    Key {
        keys: "Tab",
        does: "switch between the two lists",
        footer: Some("Tab switch list"),
    },
    Key {
        keys: "Enter",
        does: "open the selected folder",
        footer: Some("Enter open"),
    },
    Key {
        keys: "Backspace",
        does: "go back",
        footer: Some("Backspace back"),
    },
    Key {
        keys: "s",
        does: "sort by size, or by least recently used",
        footer: Some("s sort"),
    },
    Key {
        keys: "c · y",
        does: "move to the Trash. y confirms, twice for a !",
        footer: Some("c clean"),
    },
    Key {
        keys: "D · Esc",
        does: "delete for good, if allowed. Type the name; Esc stops",
        footer: None,
    },
    Key {
        keys: "u",
        does: "the folders attic could not read",
        footer: Some("u unreadable"),
    },
    Key {
        keys: "q",
        does: "quit",
        footer: Some("q quit"),
    },
    Key {
        keys: "?",
        does: "this help (any key closes it)",
        footer: Some("? help"),
    },
];

/// What a tag on a suggestion's row means.
pub struct Tag {
    /// As the row draws it.
    pub name: &'static str,
    /// What it means.
    pub means: &'static str,
}

/// Everything a suggestion's row can draw next to its path.
pub const TAGS: [Tag; 3] = [
    Tag {
        name: "!",
        means: "unsaved git work, a macOS library, or used in the last week",
    },
    Tag {
        name: "rebuildable",
        means: "its tool makes it again (build output, caches)",
    },
    Tag {
        name: "untouched",
        means: "how long since you last used it",
    },
];

/// Why "Could free" is an estimate.
pub const COULD_FREE: [&str; 2] = [
    "The suggestions' total. Space comes back once the Trash is emptied.",
    "Local Time Machine snapshots can keep deleted space until macOS thins them.",
];

/// The features marked beta: their output may change in a minor release
/// (CLAUDE.md has the rule for ending beta). A new one is a deliberate edit
/// here, in the README and in `--help`.
pub const BETA: [&str; 3] = [
    "attic suggest --json",
    "attic suggest --explain",
    "known-folder names",
];

static FOOTER: LazyLock<String> = LazyLock::new(|| {
    KEYS.iter()
        .filter_map(|k| k.footer)
        .collect::<Vec<_>>()
        .join(" · ")
});

/// The key hint line under the screen.
pub fn footer_keys() -> &'static str {
    &FOOTER
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_footer_is_the_keys_that_have_a_short_form() {
        assert_eq!(
            footer_keys(),
            "↑↓ move · Tab switch list · Enter open · Backspace back · s sort · c clean · u unreadable · q quit · ? help"
        );
    }

    #[test]
    fn every_key_on_key_matches_has_a_row() {
        let source = include_str!("app.rs");
        let production = source.split("#[cfg(test)]").next().unwrap();
        let listed: String = KEYS.iter().map(|k| k.keys).collect::<Vec<_>>().join(" ");
        let mut missing = Vec::new();
        let mut rest = production;
        while let Some(at) = rest.find("KeyCode::Char('") {
            let after = &rest[at + "KeyCode::Char('".len()..];
            let ch = after.chars().next().unwrap();
            if !listed.contains(ch) {
                missing.push(ch.to_string());
            }
            rest = after;
        }
        for (code, shown) in [
            ("KeyCode::Tab", "Tab"),
            ("KeyCode::Enter", "Enter"),
            ("KeyCode::Esc", "Esc"),
            ("KeyCode::Backspace", "Backspace"),
            ("KeyCode::Up", "↑"),
            ("KeyCode::Down", "↓"),
        ] {
            if production.contains(code) && !listed.contains(shown) {
                missing.push(code.to_string());
            }
        }
        assert!(
            missing.is_empty(),
            "keys with no row in help.rs: {missing:?}"
        );
    }

    #[test]
    fn the_beta_list_is_pinned() {
        assert_eq!(
            BETA,
            [
                "attic suggest --json",
                "attic suggest --explain",
                "known-folder names"
            ],
            "marking a feature beta, or ending it, is a deliberate edit"
        );
    }
}
