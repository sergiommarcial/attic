# Data flow, level 1

Processes and stores inside attic. Square-bracket stores are on disk, except
the pending map, which is memory.

```mermaid
flowchart LR
  fsevents(("FSEvents"))
  disk(("Disk"))
  person(("Person"))
  finder(("Finder"))
  notif(("Notification Center"))
  pending[("pending map, memory")]
  db[("attic.db")]
  cfg[("config.toml")]
  watch("watching: batch events")
  apply("inventory: apply_batch, full_scan, reconcile")
  suggest("suggestions: pick and assess")
  notify("alerts: policy and notifier")
  trash("cleanup: move_to_trash")
  app("terminal app")
  fsevents --> watch
  watch --> pending
  pending -->|due folders| apply
  disk --> apply
  cfg --> apply
  apply --> db
  db -->|candidates| suggest
  suggest -->|total| notify
  db <-->|baseline| notify
  notify --> notif
  db --> app
  suggest --> app
  disk -->|mdls, git| suggest
  person --> app
  app --> trash
  trash --> finder
  trash -->|remove_subtree| db
```

The service writes the database. The app and `attic status` read it, and the
app writes it only through `cleanup`. Both go through the `inventory` entry.
