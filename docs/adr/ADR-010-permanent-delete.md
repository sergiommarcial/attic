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
- `D` on a very large folder used to block the screen until `remove_dir_all`
  returned. Fixed 2026-12-18 (issue #19), see the second update at the end.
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

## Update 2026-12-18: progress and stop

Issue #19. `delete_permanently` no longer calls `fs::remove_dir_all`. It lists
the tree breadth first, unlinks files (symlinks are unlinked, never followed),
then removes the folders deepest first, and every 64 removals it calls a
`watch` closure with the count so far. The TUI passes a closure that redraws a
counter at most every 100 ms and checks for `Esc` without blocking; `Esc`
makes the closure return `Break` and the walk ends as `DeleteOutcome::Stopped
{ removed, of }`. `of` is the file count the store held when the delete began,
so the counter says "about".

A stop and a failure partway leave the store behind the disk. `cleanup` rescans
that folder with `scan_subtree` and `replace_subtree` (or `remove_subtree` if
it is gone) before it returns, so the screen is right at once and the service
has nothing to repair. The ledger keeps its first line, written before the
delete; a stop adds a second one, `stopped`, with the path and both counts. That
second line is best effort and never rotates the file: the delete is already on
record.

```mermaid
sequenceDiagram
  participant U as User
  participant T as TUI
  participant C as cleanup
  participant D as Disk
  participant S as Store
  U->>T: type the name, Enter
  T->>C: delete_permanently(watch)
  C->>C: checks, ledger line
  loop every 64 removals
    C->>D: unlink files, remove folders
    C->>T: watch(progress)
    T->>U: redraw counter
    U-->>T: Esc (a race: may land after the last file)
    T-->>C: Break
  end
  C->>D: rescan the folder
  C->>S: replace_subtree or remove_subtree
  C-->>T: Deleted or Stopped
```

The states are in `docs/diagrams/contexts/cleanup.md`.

Rejected: a worker thread with a channel (a second database connection and a
join to get wrong, for no gain: the walk is already the slow part), and a
fixed time check instead of a count (needs a clock in the loop, and the tests
would sleep). Rejected: undoing what was deleted on a stop; it cannot be done,
and the screen says so.

Speed against `fs::remove_dir_all`, same process, fresh tree each run, 16
runs after a warm-up, median (p90) in ms, release build:

| Case | `remove_dir_all` | `remove_tree` | Ratio |
|---|---|---|---|
| typical, 3,030 entries | 90.4 (92.6) | 85.6 (92.8) | x0.95 |
| stress, 100,100 entries | 3444 (3522) | 3705 (3776) | x1.08 |
| empty folder | 0.0 (0.1) | 0.0 (0.1) | x1.04 |

The stress case is 0.26 s slower on a 3.4 s delete that now shows a counter.
Measured with a throwaway test, not kept; `benches/` cannot build this against
`main` until the new signature is merged.

