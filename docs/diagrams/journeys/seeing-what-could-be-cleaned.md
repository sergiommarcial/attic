# Seeing what could be cleaned

The person opens the terminal app, finds something big and old, and moves it
to the Trash.

```mermaid
sequenceDiagram
  actor U as Person
  participant App as Terminal app (edge)
  participant Inv as inventory
  participant Sug as suggestions
  participant Cl as cleanup
  participant F as Finder
  U->>App: attic
  App->>Inv: Store::open, largest_dirs, candidates
  App->>Sug: suggest with no probe
  App-->>U: first frame, Largest folders and Suggestions
  App->>Sug: assess picks with a cached probe
  Note over App,Sug: warnings for unsaved git work appear on the next draw
  U->>App: Enter on a folder, browse
  App->>Inv: children of the folder
  U->>App: c on a row
  App->>Sug: is_protected
  alt protected path
    App-->>U: message, open it and clean what is inside
  else
    App-->>U: confirmation, with warnings
    U->>App: confirm, twice when there is a warning
    App->>Cl: move_to_trash
    Cl->>F: move the path
    F-->>Cl: moved
    Cl->>Inv: remove_subtree
    Cl-->>App: Moved with bytes
    App-->>U: Moved to the Trash, space frees once it is emptied
  end
```

With `allow_permanent_delete = true` the person can press `D` instead of `c`:
the app asks `cleanup` whether the path may be deleted for good (the same
`is_protected` check, plus the roots, the store, symlinks and unsaved git work)
and then asks for the name to be typed. Enter with the exact name calls
`delete_permanently`, which writes the ledger line, removes the path and
drops the rows. See [cleanup](../contexts/cleanup.md) for its states.

Where it can go wrong: the path is already gone (rows dropped, "already
gone"), Finder refuses (nothing changes, the error is shown), or the store is
busy after Finder moved it (still `Moved`, the service drops the rows).
