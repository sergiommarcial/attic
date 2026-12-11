# ADR-008: Unified Logging Through syslog

**Status:** Accepted, built 2026-12-11.

## Context

The service wrote its messages with `eprintln!`, and launchd kept stderr in
`~/Library/Logs/attic`. That works for someone who knows the file is there.
Console.app and `log show` do not see it, so a person looking for why attic
used a core for an hour finds nothing in the places macOS tells them to look.

The messages name folders: a slow rescan says which one, a lost-history
rescan lists the roots. The system log is kept by macOS, shown to anyone who
opens Console with admin rights and bundled into sysdiagnose reports. Folder
names are the one thing attic promises not to spread, even locally.

`libc` is already a dependency of `attic-core`. `os_log` proper (a subsystem,
categories, `<private>` redaction) needs either the `oslog` crate, which adds
a C shim and a build step, or calls to private symbols.

## Decision

Owner decisions, 2026-12-11: `syslog(3)` and no folder names in the system
log.

- `kernel::record(level, full, public)` writes `full` to stderr, as before,
  and, once `kernel::enable_system_log()` was called, `public` to
  `syslog(3)` at the matching priority. macOS routes that into unified
  logging under the process name, so `log show --predicate 'process ==
  "attic"'` and Console.app find it. There is no subsystem or category.
- Only `attic daemon` enables it. Tests, `attic scan` and the terminal app
  write to stderr only.
- The caller writes both texts. The public one gives counts, timings and
  what happened, never a path, an error that may quote one, or file contents.
  A slow rescan reads `slow rescan (subtree, 1234 entries) took 1.8s`; the
  stderr file keeps `slow rescan of /Users/me/repos/x/target ...`.
- Levels: `Error` for the exit of a command, `Warning` for slow rescans, lost
  events, a bad config and a failed notification, `Notice` for the daemon
  starting, the first scan finishing (entries and seconds) and a restart after
  the roots changed. Unified logging keeps all three at its default settings.
- A `NUL` in a message is dropped, not an error: logging must not fail the
  service. A closed stderr is ignored for the same reason.
- The log lives in `kernel`, the shared kernel, because every context logs
  and none should depend on another to do it. It is a few functions and no
  state beyond one flag.

```mermaid
sequenceDiagram
  participant C as a context (apply, service, config)
  participant K as kernel record
  participant E as stderr, launchd file
  participant S as syslog
  participant U as unified logging
  C->>K: level, full line, public line
  K->>E: full line
  alt daemon started with the system log enabled
    K->>S: public line at the level's priority
    S->>U: stored under process attic
  end
```

```mermaid
stateDiagram-v2
  [*] --> StderrOnly: process starts
  StderrOnly --> StderrAndSystemLog: attic daemon calls enable_system_log
  StderrAndSystemLog --> StderrAndSystemLog: record
  StderrOnly --> StderrOnly: record
```

## Update, 2026-12-11

[ADR-009](ADR-009-log-levels-from-the-config.md) adds `info` and `debug`
levels and a `log_level` key in the config. The decisions here stand; the
"Not built" list below lost its first item (levels below Notice) to it.

## Diagrams

- [kernel](../diagrams/contexts/kernel.md), with the log.
- [Data flow, level 0](../diagrams/dataflow/level-0.md) and
  [level 1](../diagrams/dataflow/level-1.md): the system log as an outside
  system.

## Domain documents

- [Glossary](../glossary.md): public line.
- `crates/attic-core/src/kernel/log.rs` and the `kernel` entry.
- README, "Where things live": how to read it.

## Consequences

- `log show --predicate 'process == "attic"'` and Console.app show what the
  service did, with no folder names.
- Two texts per message, written by the caller, so a new log line has to
  decide what is public. A review can check each `record` call's last
  argument.
- No subsystem or category, so filtering is by process name, and a second
  program called `attic` would mix in.
- The system log shows `Df` (default) lines; nothing is `<private>`, because
  syslog has no redaction. That is why the public text is written to hold
  nothing private.
- Not built: log levels below Notice, a per-category switch, a way to turn
  the system log off from the config.

## Alternatives considered

- **The `oslog` crate (os_log).** Gives a subsystem, categories and
  redaction, and would let paths go in as `<private>`. Rejected for now: a C
  shim and a build step for a daemon that logs a handful of lines a day.
  Revisit if the log grows categories.
- **Calling `os_log` by hand.** Built on C macros and private symbols, so it
  breaks across macOS versions. Rejected.
- **Paths in the system log.** Easier to debug from Console. Rejected by the
  owner: folder names stay in the stderr file.
- **A logging crate (`log`, `tracing`).** More machinery than five call
  sites need, and `tracing` brings a tree of dependencies. Rejected.

## Open questions

None.
