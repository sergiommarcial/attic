# ADR-007: Domain contexts in attic-core

**Status:** Proposed. Partly built: `kernel`, `inventory`, `watching` and `suggestions` exist; `cleanup`, `alerts` and `service` are still flat modules.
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
   context has a diagram file, and every ADR from 007 up has `## Diagrams`
   and `## Domain documents`.

## Diagrams

Target context map, marked ADR-007. It moves to
[docs/diagrams/contexts/overview.md](../diagrams/contexts/overview.md) as the
main diagram when this is built.

```mermaid
flowchart LR
  service --> watching
  service --> inventory
  service --> suggestions
  service --> alerts
  watching --> inventory
  suggestions --> inventory
  cleanup --> inventory
  service --> kernel
  watching --> kernel
  inventory --> kernel
  suggestions --> kernel
  cleanup --> kernel
  alerts --> kernel
```

A context's lifecycle is the lifecycle of the code, not of data, so no state
diagram sits here. The states of each context's things (a pending folder, a
trash move, a notification) are in `docs/diagrams/contexts/` once built.

## Domain documents

- [Glossary](../glossary.md)
- [Diagram index](../diagrams/README.md) and
  [context map](../diagrams/contexts/overview.md)
- Public entries: `crates/attic-core/src/<context>/mod.rs` once built.

## Consequences

- A change in one context cannot quietly reach into another. A new import
  that breaks the map fails a test.
- The store's `meta` keys are known in one place, so a rename or a schema
  change touches one context.
- Every caller's `use` line changes once. There is no compatibility path.
- More files and a few more small functions on `inventory`'s entry.
- Speed does not change. The `store`, `scan` and `apply` moves are measured
  before hand-over.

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

1. Is `disk` (volume capacity) part of `inventory`? Default here: yes, since
   the TUI shows it beside the totals.
2. Should the notification baseline get a table of its own? Default: no,
   a `meta` key behind an `inventory` operation. A table needs schema 2 and
   its own ADR.
3. If the audit finds rules in `service`, do they go to `inventory` or does
   `service` get its own domain files? Decided in the audit and flagged.
