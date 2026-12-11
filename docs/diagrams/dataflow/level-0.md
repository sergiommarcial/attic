# Data flow, level 0

Nothing leaves the machine. attic reads the disk and its own config, keeps a
local database and shows the person a terminal and a notification.

```mermaid
flowchart LR
  person(("Person"))
  attic(("attic"))
  disk[("Disk and Spotlight")]
  fsevents(("FSEvents"))
  finder(("Finder and the Trash"))
  notif(("Notification Center"))
  launchd(("launchd"))
  db[("attic.db")]
  cfg[("config.toml")]
  fsevents -->|changed folders| attic
  disk -->|sizes, times, git state| attic
  cfg -->|settings| attic
  attic <-->|entries and bookkeeping| db
  attic -->|a path to move| finder
  attic -->|a message| notif
  launchd -->|starts and restarts the daemon| attic
  person -->|keys, confirmations| attic
  attic -->|lists, warnings| person
```

No network call exists in the program. The only processes it starts are
`mdls`, `git`, `osascript` and Finder (through the `trash` crate).
