# Diagrams

Mermaid inside Markdown. GitHub draws it and a diff shows what changed.

| File | Shows |
|---|---|
| [contexts/overview.md](contexts/overview.md) | The context map: which context may use which |

More files are listed here as they are added (one per context, journeys,
data flows).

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
