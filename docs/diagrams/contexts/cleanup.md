# cleanup

Moving what the user chose to the Trash, through Finder so "Put Back" works,
and dropping its rows from the store. The only code in attic that moves or
removes a user file, and only the terminal app calls it, after a confirmation.
It owns no data and tells `inventory` to forget a path through
`Store::remove_subtree`.

## Neighbours

```mermaid
flowchart LR
  cleanup --> inventory
  cleanup --> kernel
```

The service never uses it: it never deletes anything.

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
