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

Where it can go wrong: the path is already gone (rows dropped, "already
gone"), Finder refuses (nothing changes, the error is shown), or the store is
busy after Finder moved it (still `Moved`, the service drops the rows).
