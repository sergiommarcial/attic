# Staying current

Files change on disk. The store follows, and the person is told when enough
has built up to be worth a look.

```mermaid
sequenceDiagram
  participant FS as FSEvents
  participant W as watching
  participant S as service
  participant Inv as inventory
  participant Sug as suggestions
  participant A as alerts
  participant OS as osascript
  FS->>W: folder-level events
  W->>S: next_batch
  S->>W: Pending add, first and last seen
  Note over S,W: a folder busy for minutes stays one entry
  S->>W: take_due, quiet 5 s or pending 60 s
  W-->>S: due folders, id floor
  S->>Inv: apply_batch
  Note over Inv: reads the disk first, then one short transaction
  Inv-->>Inv: rows, ancestor totals, resume point, applied batches
  S->>Inv: candidates
  S->>Sug: suggest, no probe
  Sug-->>S: total that could be freed
  S->>Inv: last_notification
  S->>A: lowered_baseline, should_notify
  alt due
    S->>A: send message
    A->>OS: display notification
    S->>Inv: record_notification
  end
```

Where it can go wrong: history is lost (a full rescan of every root, applied
at once), the config folder changes (applied at once, roots may restart the
service), the event source fails (the step returns the error and launchd
restarts the daemon after a failure), or the notification fails (logged,
the baseline is not moved, so it is tried again).
