# ADR-007: Domain contexts in attic-core

**Status:** Accepted, built 2026-12-11. Behavior and tests are unchanged, and
speed too: every scenario within x0.99 to x1.01 of 0.2.0 (see Speed).
Amends [ADR-001](ADR-001-store-and-events.md) (its module list).

## Context

`attic-core` is 15 flat modules. They are named after what they do
technically (`store`, `scan`, `apply`, `events`) or after one thing
(`probe`, `trash`), and anything may import anything. The imports happen to
have no cycle today, but nothing keeps it that way. Three things already
leak:

- `service` and `trash` call `Store` directly and read `meta` keys by name
  (`LAST_EVENT_ID`, `APPLIED_BATCHES`), so the store's layout is known in
  three places.
- The terminal app reaches into 13 of the 15 modules by path.
- `events` holds both what the watcher produces and what the store consumes.

The owner's `coding-practices` skill makes domain-driven design a hard rule:
modules by business domain, one public entry each, a context owns its data,
and a test fails on a forbidden import. This ADR applies it.

## Decision

1. **Contexts stay modules of `attic-core`, not crates.** On macOS every new
   test binary costs a link and a scan. The boundary is a test, not the crate
   graph.
2. **Six contexts and a kernel:**

   | Context | Holds | Owns |
   |---|---|---|
   | `inventory` | `store`, `scan`, `apply`, `Change` and `EventBatch`, `disk` | the SQLite database and its `meta` keys |
   | `watching` | `fsevents`, `pending`, the `EventSource` port, `ScriptedEvents` | the pending map (memory only) |
   | `suggestions` | `suggest`, `probe` | nothing stored; reads `inventory` |
   | `cleanup` | `trash` | nothing stored; tells `inventory` to forget a path |
   | `alerts` | `notify` | nothing stored; the baseline lives in `inventory` meta |
   | `service` | the loop that wires the others | nothing; orchestration |
   | `kernel` | `units`, `paths`, `error`, `config` | nothing |

3. **Change types live in `inventory`.** `apply_batch` consumes `Change` and
   `EventBatch`, so they are its input language. `watching` produces them and
   depends on `inventory`, never the reverse. The `EventSource` port stays in
   `watching`.
4. **Allowed arrows** (one means "uses the public entry of"):
   `watching -> inventory`, `suggestions -> inventory`, `cleanup -> inventory`,
   `service -> watching, inventory, suggestions, alerts`, and every context
   `-> kernel`. The binary uses `service`, `inventory`, `suggestions`,
   `cleanup`, `alerts` and `kernel`, never an internal file.
5. **Own your data.** `inventory` exposes named operations (`resume_point`,
   `applied_batches`, `forget`, the notification baseline) and keeps the
   `meta` key strings private.
6. **Layers only where a file mixes them.** `store` (rules for ancestor totals
   vs SQLite), `probe` (the port and doubles vs Spotlight and git), `trash`
   (the port and rules vs Finder) and `notify` (policy vs `osascript`) are
   split. The rest stay whole.
7. **One public entry per context:** its `mod.rs` with explicit `pub use`.
   Inner files are private. Old paths such as `attic_core::store::Store` go
   away in one change, with no shim.
8. **The TUI, `launchd` and `commands` are edges.** They translate and
   delegate. Rules found in `tui/app.rs` move to the context that owns them.
9. **`crates/attic-core/tests/architecture.rs` enforces it:** no import of
   another context's inner file, only arrows in the allowed map, no cycle,
   the map equals the arrows in `docs/diagrams/contexts/overview.md`, every
   context has a diagram file, and every ADR from 007 up has `## Diagrams` and `## Domain documents`.

## Built as decided, with these differences

- **No `forget`.** `Store::remove_subtree` already says it, and `cleanup`
  uses it.
- **More named operations than listed.** Besides `resume_point`,
  `applied_batches` and the baseline: `scan_done_at`, `scan_progress`,
  `record_scan_progress`, `finish_scan`, `activity` (the app's redraw stamp,
  one value in place of four `meta` reads), and on `Tx` `set_resume_point`
  and `count_applied_batch`. `meta` and `set_meta` are private to `inventory`.
- **Config rules went to `kernel`.** `load_config`, `reload_config` and
  `roots` were in `service`; they are config rules.
- **`reconcile` went to `inventory`**, as a function over the store, the
  roots and the config. This answers open question 3.
- **The baseline rule went to `alerts`** (`lowered_baseline`), so `service`
  holds no policy. Recording a notification now writes the total and the time
  in one transaction (before, two).
- **`disk::usage` is exported as `volume_usage`.** Open question 1 stays as
  decided: `disk` is in `inventory`.
- **The suggestion module is `picking.rs`**, so the file isn't named like its
  `suggest` function.

## Diagrams

- [Context map](../diagrams/contexts/overview.md), the arrows of the test's
  allowed map.
- One file per context, with neighbours, owned data and states:
  [inventory](../diagrams/contexts/inventory.md),
  [watching](../diagrams/contexts/watching.md),
  [suggestions](../diagrams/contexts/suggestions.md),
  [cleanup](../diagrams/contexts/cleanup.md),
  [alerts](../diagrams/contexts/alerts.md),
  [service](../diagrams/contexts/service.md),
  [kernel](../diagrams/contexts/kernel.md).
- Journeys: [Seeing what could be cleaned](../diagrams/journeys/seeing-what-could-be-cleaned.md),
  [Staying current](../diagrams/journeys/staying-current.md).
- Data flow: [level 0](../diagrams/dataflow/level-0.md),
  [level 1](../diagrams/dataflow/level-1.md).

```mermaid
flowchart LR
  service --> watching
  service --> inventory
  service --> suggestions
  service --> alerts
  watching --> inventory
  suggestions --> inventory
  cleanup --> inventory
```

Every context also uses `kernel`. A context's things have lifecycles (a
pending folder, a trash move, a notification), drawn in its file.

How a change reaches the store and the person, through the entries only (the
same path as [Staying current](../diagrams/journeys/staying-current.md), one
level up):

```mermaid
sequenceDiagram
  participant W as watching
  participant S as service
  participant I as inventory
  participant G as suggestions
  participant A as alerts
  W->>S: EventBatch
  S->>I: apply_batch
  S->>G: suggest over inventory candidates
  S->>A: should_notify with the baseline from inventory
  A-->>S: due or not
  S->>I: record_notification
```

What the architecture test does to a `crate::` path in a context:

```mermaid
stateDiagram-v2
  [*] --> Written
  Written --> Rejected: root import, unknown module, or another context's inner file
  Written --> Checked: path into a context entry
  Checked --> Rejected: arrow not in the allowed map, or a cycle
  Checked --> Accepted
  Rejected --> [*]: the test fails
  Accepted --> [*]
```

## Domain documents

- [Glossary](../glossary.md)
- [Diagram index](../diagrams/README.md)
- Public entries: `crates/attic-core/src/<context>/mod.rs`.
- The test that enforces the boundaries: `crates/attic-core/tests/architecture.rs`.

## Consequences

- A change in one context cannot quietly reach into another. A new import
  that breaks the map fails a test.
- The store's `meta` keys are known in one place, so a rename or a schema
  change touches one context.
- Every caller's `use` line changes once. There is no compatibility path.
- More files and a few more small functions on `inventory`'s entry.
- Speed does not change: measured against 0.2.0 on 21 scenarios, typical and
  stress, none moved by more than 1%. `benches/` names the library through
  `attic_bench::api`, so a base ref from before the contexts still builds.

## Speed

Measured 2026-12-11 on an arm64 Mac with 10 cores, 15 runs each, `make bench BASE=8b21c10` (0.2.0, before the contexts). Median and p90 per scenario; `new` is this ADR built.

**scan**

| Scenario | 0.2.0 | new | change | p90 0.2.0 | p90 new |
|---|---|---|---|---|---|
| **Typical:** project, 3k files | 3.1 ms | 3.1 ms | x1.00 | 3.3 ms | 3.5 ms |
| **Typical:** home-like tree, 146k files | 161 ms | 161 ms | x1.00 | 164 ms | 163 ms |
| Stress: home-like tree, every file a row | 165 ms | 167 ms | x1.01 | 168 ms | 169 ms |
| Stress: 400 folders, 8k files | 9.4 ms | 9.5 ms | x1.00 | 10.0 ms | 10.1 ms |
| Stress: one folder, 100k files | 204 ms | 203 ms | x1.00 | 205 ms | 206 ms |

**probe**

| Scenario | 0.2.0 | new | change | p90 0.2.0 | p90 new |
|---|---|---|---|---|---|
| **Typical:** project, 2k files, 10 branches, clean | 39.8 ms | 40.1 ms | x1.01 | 40.5 ms | 41.5 ms |
| **Typical:** same project, one untracked file | 10.0 ms | 10.1 ms | x1.01 | 10.6 ms | 10.9 ms |
| **Typical:** ignored node_modules (10k files) inside a repo | 17.7 ms | 17.7 ms | x1.00 | 18.4 ms | 18.3 ms |
| **Typical:** folder holding 5 clean projects | 224 ms | 223 ms | x1.00 | 227 ms | 228 ms |
| **Typical:** plain folder, 500 files, no repo | 0.3 ms | 0.3 ms | x1.00 | 0.3 ms | 0.3 ms |
| Stress: clean repo, 20k files | 57.5 ms | 57.5 ms | x1.00 | 58.0 ms | 59.1 ms |
| Stress: dirty repo, 20k files | 49.1 ms | 49.0 ms | x1.00 | 50.5 ms | 49.4 ms |
| Stress: clean repo, 300 branches, 1000 commits | 33.0 ms | 33.0 ms | x1.00 | 33.7 ms | 33.7 ms |
| Stress: clean repo, 1000 branches, 300 commits | 51.9 ms | 52.1 ms | x1.00 | 53.6 ms | 52.5 ms |
| Stress: folder holding 40 clean repos | 1.6 s | 1.6 s | x1.00 | 1.6 s | 1.6 s |
| Stress: 100k files, no repo | 47.3 ms | 47.1 ms | x1.00 | 47.7 ms | 47.5 ms |
| Stress: folder inside a repo, 20k untracked files | 17.6 ms | 17.8 ms | x1.01 | 18.3 ms | 18.5 ms |
| Stress: clean tracked folder inside a repo | 8.6 ms | 8.6 ms | x1.01 | 9.0 ms | 9.1 ms |

**store**

| Scenario | 0.2.0 | new | change | p90 0.2.0 | p90 new |
|---|---|---|---|---|---|
| **Typical:** rewrite a project of 3k entries, 12 levels down, 20 times | 123 ms | 122 ms | x1.00 | 123 ms | 123 ms |
| **Typical:** remove and replace a path the store does not hold, 20k times | 134 ms | 133 ms | x0.99 | 135 ms | 135 ms |
| Stress: rewrite one folder of 100k files, 3 times | 613 ms | 614 ms | x1.00 | 617 ms | 619 ms |

Nothing is slower by more than 1% at the median. The p90 columns differ by at most 1.1 ms, and the differences go both ways (probe on a clean 20k-file repo up, on 1000 branches down), which is noise, not a trend. The README Performance table gets no `next` column: no number moved.

## Alternatives considered

- **Separate crates per context.** Rejected: each crate adds test binaries,
  and on this machine linking and scanning them costs more than running them.
- **Keep the flat modules and add only the import test.** Rejected: it fixes
  nothing about naming, ownership of `meta` keys or the callers' reach, and
  the test would have no contexts to check.
- **A lighter regroup with no layer splits.** Rejected for `store`: the
  ancestor-total rules and the SQLite code in one 573-line file are the
  hardest thing to review.

## Open questions

None left from the plan. Whether `disk` deserves its own context is a question for when it grows past one function.

Original list, kept for the record:

1. Is `disk` (volume capacity) part of `inventory`? Default here: yes, since
   the TUI shows it beside the totals.
2. Should the notification baseline get a table of its own? Default: no,
   a `meta` key behind an `inventory` operation. A table needs schema 2 and
   its own ADR.
3. If the audit finds rules in `service`, do they go to `inventory` or does
   `service` get its own domain files? Decided in the audit and flagged.
