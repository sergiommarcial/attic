# inventory

What is on the disk, as the store holds it. It owns the SQLite database
(`~/Library/Application Support/attic/attic.db`) and every key in its `meta`
table. Nothing else reads or writes them.

## Neighbours

```mermaid
flowchart LR
  watching --> inventory
  suggestions --> inventory
  cleanup --> inventory
  service --> inventory
  inventory --> kernel
```

The binary (`attic scan`, `attic status`, the terminal app) also uses the
entry. Rows are read by `suggestions` as `Entry` values, never as SQL.

## Data owned

```mermaid
erDiagram
  ENTRY {
    blob path PK
    blob parent FK
    int kind "folder or file"
    int size "allocated bytes, everything below for a folder"
    int files
    int small_files "direct files under min_file_size, no row"
    int small_bytes
    int newest_mtime
    int last_used
    int flags "cachedir, git, unreadable"
  }
  ENTRY |o--o{ ENTRY : "parent"
  META {
    text key PK
    text value
  }
```

`meta` keys, all private to `bookkeeping.rs`: `fsevents_last_id` (the resume
point), `applied_batches`, `full_scan_done_at`, `scan_progress`,
`last_notified_total`, `last_notified_at`. The last two are the notification
baseline, kept here so `alerts` stays free of storage.

A folder's totals cover everything below it. `replace_subtree`,
`remove_subtree` and `put_entry` move every ancestor's totals (`totals.rs`).
Descendants are found by a byte range (`root/` to `root0`), never `LIKE`.

## States

The store as a whole.

```mermaid
stateDiagram-v2
  [*] --> Empty
  Empty --> Scanning: full_scan starts
  Scanning --> Scanning: progress recorded
  Scanning --> Scanned: finish_scan
  Scanned --> Scanned: apply_batch, resume point and applied batches move
  Scanned --> Scanned: reconcile scans a root that has no rows
```

A folder row that could not be read:

```mermaid
stateDiagram-v2
  [*] --> Readable
  Readable --> Unreadable: scan gets a permission error, size 0
  Unreadable --> Readable: reconcile finds read_dir works again
```
