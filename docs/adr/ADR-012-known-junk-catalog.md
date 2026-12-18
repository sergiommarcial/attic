# ADR-012: A catalog of known junk

**Status:** Accepted, built 2026-12-18. Extends the `rebuildable` tag of
[ADR-003](ADR-003-suggestion-selection.md). Deletes nothing new:
[ADR-010](ADR-010-permanent-delete.md) and the Trash-only default are
unchanged.

## Context

attic marks a pick `rebuildable` when it sits in `node_modules`, `.venv`,
`__pycache__` or under `~/Library/Caches`. That says "its tool makes it
again", and nothing more. The biggest wins on a developer's Mac are named
things that a person recognizes by name and does not dare to touch: Xcode's
`DerivedData`, simulator data, Cargo's downloads, Homebrew's downloaded
bottles, Gradle and npm caches. Other disk cleaners ship a list of these
with a label and the tool's own clean command. attic has the sizes already;
it lacks the names.

Two shapes were considered: only recognize and label these paths (A), or
also run the tool's own command, such as `brew cleanup` or `docker system
prune` (B). B is a new way to delete and needs the owner's word.

## Decision

**Shape A.** A table in `suggestions/known_junk.rs`, a Rust array of home
relative prefixes, each with a label, a hint and whether the tool rebuilds
it. It is code, not a config file, until someone needs to edit it.

| Under `~/` | Label | Rebuilt by its tool |
|---|---|---|
| `Library/Developer/Xcode/DerivedData` | Xcode build output | yes |
| `Library/Developer/Xcode/iOS DeviceSupport` | Xcode device support files | yes |
| `Library/Developer/CoreSimulator/Caches` | Simulator caches | yes |
| `Library/Developer/CoreSimulator/Devices` | iOS simulators | no: they hold app data |
| `.cargo/registry`, `.cargo/git` | Cargo downloads | yes |
| `.npm/_cacache` | npm cache | yes |
| `.gradle/caches` | Gradle caches | yes |
| `.m2/repository` | Maven downloads | yes |
| `Library/Caches/Homebrew` | Homebrew downloads | yes |
| `Library/Caches/CocoaPods` | CocoaPods cache | yes |
| `Library/Caches/pip`, `.cache/pip` | pip cache | yes |
| `.cache/uv` | uv cache | yes |

- **A path matches on its prefix**, and so does anything inside it, like
  `rebuildable` does for `node_modules`.
- **`assess` looks it up after picking**, never per scanned entry, from the
  path alone: no disk access, no probe. A row costs one pass over a table of
  about fifteen entries. The service never calls it.
- **A known path is `rebuildable`** when its table row says so, in addition
  to the old rules. Simulators are labelled and not marked rebuildable,
  because the folder holds each simulated device's app data.
- **Where it shows.** `attic suggest` prints the label after the tags and
  carries `known` (`label`, `hint`) in `--json`. The confirmation dialogs
  for the Trash and for delete for good show the label and the hint above
  the question. The row in the list keeps its columns, so the layout the
  README demos draw does not change.
- **The hint is words.** It names the tool's own command, such as `brew
  cleanup` or `xcrun simctl delete unavailable`, for a person who prefers
  it. attic never runs it, and cleaning still goes through `cleanup` to the
  Trash.

```mermaid
sequenceDiagram
  participant P as picking
  participant A as assess
  participant K as known_junk
  participant U as TUI or suggest
  P->>A: a pick, after ranking
  A->>K: known_junk(path, home)
  K-->>A: label, hint, rebuildable, or nothing
  A-->>P: rebuildable set, known set
  P-->>U: the item
  U->>U: label in suggest and in the dialogs
```

```mermaid
stateDiagram-v2
  [*] --> Plain: a pick
  Plain --> Known: path is, or is inside, a table entry
  Plain --> Rebuildable: inside node_modules, .venv, __pycache__ or ~/Library/Caches
  Known --> Rebuildable: the entry says its tool rebuilds it
  Known --> Labelled: the entry says it does not (simulators)
  Plain --> [*]
  Rebuildable --> [*]
  Labelled --> [*]
```

## Diagrams

- [suggestions](../diagrams/contexts/suggestions.md): `assess` gains a lookup.
- [Context map](../diagrams/contexts/overview.md): unchanged, the table is
  inside `suggestions`.

## Domain documents

- [Glossary](../glossary.md): known junk.
- `crates/attic-core/src/suggestions/known_junk.rs`.
- README, "What it suggests".

## Consequences

- A person sees "Xcode build output" and not an unlabelled 40 GB folder.
- The table is a claim about other tools' folders, and tools move them. A
  wrong entry only mislabels or misses; it cannot delete, because every
  clean still asks. A moved folder loses its label until the table follows.
- Only a path under home matches. A tool configured to keep its data
  elsewhere (`CARGO_HOME`, a Gradle home) is not recognized, and the
  ordinary rules still apply to it.
- Adding an entry is a one-line change plus a test.
- The plan's outline named `~/.npm/_cacheable`; npm's folder is `_cacache`.

## Alternatives considered

- **Shape B, run each tool's clean command.** Not built. It is a second
  way to delete, with a ledger line and a confirmation that shows the
  command, and it changes ADR-010. It waits for the owner's decision; the
  plan keeps it as an unscheduled task.
- **A config file of extra paths.** Not now: nobody has asked, and a typo
  there would change what a screen calls safe.
- **Show the label in the list row.** Rejected: the tag column is a fixed
  11 cells and the layout is pinned by a test and by the README demos. A
  longer label would push the path.
- **Docker.** Left out: its data folder holds volumes with user data, and
  the right cleanup is `docker system prune`, which is shape B.

## Open questions

Shape B, with the owner (plan, Task 3).
