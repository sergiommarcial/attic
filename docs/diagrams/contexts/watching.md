# watching

How attic learns that folders changed: the FSEvents stream, the `EventSource`
port the service reads it through, and the pending map that holds changes
back until a folder has gone quiet. It owns no stored data. The pending map is
memory only; its floor is what the store keeps as the resume point.

## Neighbours

```mermaid
flowchart LR
  watching --> inventory
  watching --> kernel
  service --> watching
```

`watching` produces `Change` and `EventBatch` values, which belong to
`inventory`, so it depends on `inventory` and never the other way.

## States

One pending folder.

```mermaid
stateDiagram-v2
  [*] --> Pending: first event, floor = id before it
  Pending --> Pending: more events, subtree wins
  Pending --> Due: quiet for 5 s, or pending for 60 s
  Pending --> Due: config folder changed, all taken at once
  Due --> Applied: take_due, one batch to apply_batch
  Pending --> Cleared: history lost, full rescan covers it
  Applied --> [*]
  Cleared --> [*]
```

The stored resume point is the lowest floor among the folders still pending,
or the newest id seen when none are (ADR-005). A restart replays from it, and
a replayed event only repeats a rescan.
