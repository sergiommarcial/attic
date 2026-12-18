# ADR-010: Permanent Delete

**Status:** Accepted, built 2026-12-11. Amends the "only the Trash" rule in
the project notes and in the README; [ADR-003](ADR-003-suggestion-selection.md)
and [ADR-007](ADR-007-domain-contexts.md) are unchanged.

## Context

attic only moved things to the Trash, through Finder. That is the safe
default, and it frees no space until the person empties the Trash. Someone
who wants the space now has to leave attic, open the Trash and empty it, and
the Trash also keeps a copy of anything attic moved, which is the opposite of
what a person wants when the folder is a 40 GB build cache.

Deleting for good is the first thing in attic that cannot be undone. The
rules that held so far (nothing deletes except `cleanup`, the service never
deletes, nothing runs without a confirmation, tests never touch the real
disk) all still have to hold, and the confirmation has to be harder than a
`y`.

## Decision

Owner decisions, 2026-12-11: both keys always available with a config
switch, the name typed to confirm, and a set of refusals.

- **Two keys.** `c` still moves to the Trash and is unchanged. `D` deletes
  for good. With `allow_permanent_delete = false` (the default), `D` only
  shows a message that says how to turn it on and does nothing else. The
  config is read when the app starts, so changing it needs a restart of the
  app. When it is on, the footer note says `D` deletes for good.
- **Typed confirmation.** `D` shows the path, the size and the file count,
  any warnings, and "It does not go to the Trash and cannot be undone", then
  waits for the item's name to be typed. Enter does nothing until the typed
  text equals the name exactly. Esc cancels. While the dialog is open every
  character is text: `q` does not quit.
- **Refusals, in this order**, in `cleanup::refusal` and checked again inside
  `delete_permanently` so no caller can skip them:
  1. a protected path (`suggestions::is_protected`: a root, home, a standard
     home folder);
  2. a system or applications path (added the same day, owner decision):
     `/System`, `/usr`, `/bin`, `/sbin`, `/private`, `/Library`, `/cores`,
     `/Applications`, `/opt` and `~/Applications`, and everything inside
     them, plus the folders `/Users` and `/Volumes` themselves (not the
     homes and disks inside). Compared without regard to case, as the macOS
     volume is. Anything under the home folder is exempt from the absolute
     list, because a home can sit under `/private` (a temp folder, a mounted
     volume) and what is in it is the person's. This applies to `D` only:
     `c` keeps its rules, so a big app in `/Applications` can still go to the
     Trash and come back with "Put Back";
  3. a path not under any scanned root;
  4. a path with no row in the store, so attic never showed it;
  5. a path that is itself a symlink;
  6. a path whose probe warnings include unsaved git work. A `c` move still
     warns and allows it; `D` does not.
  Other warnings (a macOS library, recently used) are shown in the dialog
  and do not stop the delete.
- **A record first.** `~/Library/Logs/attic/deletions.log` gets one tab
  separated line before anything is removed: unix time, `delete`, the path
  quoted and escaped, files, bytes. If the line cannot be written, nothing is
  deleted. After the delete, a `Notice` line with the file count and size
  (no path) goes to the system log through `kernel::record_system`, which the
  terminal app enables at start. It never writes to stderr, which would
  garble the screen.
- **How it removes.** `remove_dir_all` for a folder and `remove_file` for a
  file. Neither follows a symlink, so a link inside the folder is removed and
  its target is left alone. Afterwards the rows go through
  `Store::remove_subtree`; once the path is gone the result is `Deleted` even
  if the store is busy, and the service drops the rows when FSEvents reports
  the removal. A path already gone only loses its rows and is not logged.
- **Where it lives.** `cleanup::deleting`, next to the Trash move, so one
  context still owns "removes a user file". `cleanup` now uses `suggestions`
  (the protected-path rule and the `Warning` type), a new arrow in the
  context map and in the architecture test. The service still never uses
  `cleanup`.

```mermaid
sequenceDiagram
  actor U as Person
  participant App as Terminal app (edge)
  participant Cl as cleanup
  participant Sug as suggestions
  participant Inv as inventory
  participant L as deletions.log
  participant D as Disk
  U->>App: D on a row
  App->>Sug: assess, warnings from the probe
  App->>Cl: refusal
  Cl->>Sug: is_protected
  Cl->>Inv: get the row
  alt refused
    Cl-->>App: the reason
    App-->>U: message
  else
    App-->>U: dialog, type the name
    U->>App: the name, Enter
    App->>Cl: delete_permanently
    Cl->>Cl: the checks again
    Cl->>L: append the line
    Cl->>D: remove, no symlink followed
    Cl->>Inv: remove_subtree
    Cl-->>App: Deleted with bytes and files
  end
```

```mermaid
stateDiagram-v2
  [*] --> Off: allow_permanent_delete false
  [*] --> On: allow_permanent_delete true
  Off --> Off: D shows how to turn it on
  On --> Asking: D
  Asking --> Refused: a refusal applies
  Asking --> Naming: nothing refuses
  Naming --> Deleted: the exact name and Enter
  Naming --> Asking: Esc
```

## Diagrams

- [cleanup](../diagrams/contexts/cleanup.md): the new neighbour and the
  states of a delete.
- [Context map](../diagrams/contexts/overview.md): `cleanup` uses
  `suggestions`.
- [Seeing what could be cleaned](../diagrams/journeys/seeing-what-could-be-cleaned.md),
  [level 0](../diagrams/dataflow/level-0.md) and
  [level 1](../diagrams/dataflow/level-1.md).

## Domain documents

- [Glossary](../glossary.md): permanent delete, deletions ledger.
- `crates/attic-core/src/cleanup/deleting.rs` and the `cleanup` entry.
- README, "Deleting for good" and "Config".

## Consequences

- A person can free space at once, from inside attic.
- A mistake cannot be undone. The typed name, the refusals and the ledger are
  what stand between a slip and a lost folder; "Put Back" does not exist for
  this path.
- `D` on a very large folder blocks the screen until `remove_dir_all`
  returns. There is no progress or cancel. Not built.
- The check and the delete are separate steps, so a path can change between
  them (a race with another program). The check re-reads the symlink state
  right before the delete; it cannot close the gap fully.
- The ledger grew by one line per delete with no bound. Fixed 2026-12-18, see
  the update at the end.
- The config is read at start, so turning it on needs a restart of the app.
- `cleanup` depends on `suggestions`, so a change to `is_protected` changes
  what can be deleted for good as well.

## Alternatives considered

- **Only a config mode** (`delete_mode = "permanent"` changing what `c` does).
  Rejected by the owner: the same key doing two things is how someone
  deletes for good by habit.
- **A single `y`, or two as for warnings.** Rejected: a habit key. The name
  has to be read to be typed.
- **Protecting system paths for `c` too.** Rejected by the owner: moving an
  app out of `/Applications` is recoverable, and a 12 GB app is a fair
  cleanup.
- **Refusing only protected paths.** Rejected: unsaved git work is the one
  loss a person cannot see in the folder name, and the Trash move already
  exists for it.
- **Writing the ledger after the delete.** Rejected: a crash between the two
  leaves an unrecorded delete.
- **Shelling out to `rm -rf`.** Rejected: it follows nothing special and
  reports nothing, and the standard library calls do the same with typed
  errors.

## Open questions

None.

## Update 2026-12-18: the ledger is rotated

Issue #20. Policy, owner's call delegated to the implementer: a size cap with
one rotated file. Before it appends a line, `cleanup` checks the ledger; at
`LEDGER_MAX_BYTES` (1 MiB, about five thousand deletes) the file is renamed
to `deletions.log.1`, replacing the older copy, and a new `deletions.log`
starts. The history kept is therefore about two files. The rule that a line
which cannot be written stops the delete is unchanged. Failing to rotate is
not a failed write: the line is still appended (a record that is too long
beats a delete that is not on record) and a warning goes to the system log.
Rejected: an age limit (the ledger is a safety record, and age is not what
bounds the disk), and keeping every rotated file (unbounded again, only
slower). Anyone who wants the older record copies `.1` before the next
rotation.
