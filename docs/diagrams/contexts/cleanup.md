# cleanup

Moving what the user chose to the Trash, through Finder so "Put Back" works,
or deleting it for good ([ADR-010](../../adr/ADR-010-permanent-delete.md)),
and dropping its rows from the store. The only code in attic that moves or
removes a user file, and only the terminal app calls it, after a confirmation.
It owns no table. It tells `inventory` to forget a path through
`Store::remove_subtree`, and it owns one file: the deletions ledger,
`~/Library/Logs/attic/deletions.log`.

## Neighbours

```mermaid
flowchart LR
  cleanup --> inventory
  cleanup --> suggestions
  cleanup --> kernel
```

It uses `suggestions` for `is_protected` and the `Warning` type, so the rule
for protected paths and unsaved work lives in one place. The service never
uses it: it never deletes anything.

## States

One request to move a path.

```mermaid
stateDiagram-v2
  [*] --> Asked: user presses c
  Asked --> Refused: protected path
  Asked --> Confirmed: confirmation, a second one when there is a warning
  Confirmed --> AlreadyGone: the path is no longer there, rows dropped
  Confirmed --> Unchanged: Finder fails, nothing changes
  Confirmed --> Moved: Finder moved it
  Moved --> Moved: rows dropped, or left to the service if the store is busy
  Refused --> [*]
  AlreadyGone --> [*]
  Unchanged --> [*]
  Moved --> [*]
```

Once Finder has moved the path the result is `Moved`, even if the store is
busy: the service drops the rows when FSEvents reports the move.

One request to delete a path for good (`D`):

```mermaid
stateDiagram-v2
  [*] --> Asked: user presses D
  Asked --> Explained: allow_permanent_delete is off
  Asked --> Refused: protected, a system or applications path, outside the roots, not listed, a symlink, or unsaved git work
  Asked --> Naming: the name must be typed
  Naming --> Naming: a character, or Backspace
  Naming --> Cancelled: Esc
  Naming --> Checked: Enter with the exact name
  Checked --> Refused: the checks run again
  Checked --> AlreadyGone: the path is no longer there, rows dropped
  Checked --> Unlogged: the ledger line cannot be written, nothing deleted
  Checked --> Deleting: ledger line written, files removed one by one
  Deleting --> Deleting: progress reported every 64 files
  Deleting --> Deleted: all removed, rows dropped
  Deleting --> Stopped: Esc, the rest stays, rows rescanned, second ledger line
  Deleting --> Failed: an error partway, rows rescanned, second ledger line
  Explained --> [*]
  Refused --> [*]
  Cancelled --> [*]
  AlreadyGone --> [*]
  Unlogged --> [*]
  Deleted --> [*]
  Stopped --> [*]
  Failed --> [*]
```

The ledger line is written before the delete, so a delete is never
unrecorded. A stop or a failure partway through a big folder leaves what was
not yet removed; `cleanup` rescans that folder right away so the rows match
the disk, and writes a `stopped` line with the counts.
