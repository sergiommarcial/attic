# Diagrams

Mermaid inside Markdown. GitHub draws it and a diff shows what changed.

| File | Shows |
|---|---|
| [contexts/overview.md](contexts/overview.md) | The context map: which context may use which |
| [contexts/inventory.md](contexts/inventory.md) | The store: entries, `meta` keys, scan states |
| [contexts/watching.md](contexts/watching.md) | The event stream and the pending folder's states |
| [contexts/suggestions.md](contexts/suggestions.md) | Candidates, picks and probes |
| [contexts/cleanup.md](contexts/cleanup.md) | Moving a path to the Trash |
| [contexts/alerts.md](contexts/alerts.md) | When a notification is due |
| [contexts/service.md](contexts/service.md) | The service loop and its states |
| [contexts/kernel.md](contexts/kernel.md) | Config, paths, units, errors |
| [journeys/seeing-what-could-be-cleaned.md](journeys/seeing-what-could-be-cleaned.md) | Opening the app, browsing, moving to the Trash |
| [journeys/staying-current.md](journeys/staying-current.md) | A file changes, the store follows, a notification |
| [dataflow/level-0.md](dataflow/level-0.md) | attic and what is outside it, and that nothing leaves the machine |
| [dataflow/level-1.md](dataflow/level-1.md) | Processes and stores inside attic |

## Keeping them true

- Draw from the code, then read the diagram back against it once.
- A change to a context's entry, data or neighbours updates its file in the
  same change. A new context adds its file and its arrows.
- Every file is listed in this index. `crates/attic-core/tests/architecture.rs`
  fails when an arrow in the overview differs from the allowed map, when a
  context has no file, or when a diagram file is missing from this table.
- In sequence diagrams a semicolon ends a statement: keep it out of messages.
- Render blocks before committing (mermaid-cli with an installed Chromium,
  run from a scratch folder; nothing is added to the repo).
