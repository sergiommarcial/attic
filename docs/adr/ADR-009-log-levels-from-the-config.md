# ADR-009: Log Levels From the Config

**Status:** Accepted, built 2026-12-11. Extends [ADR-008](ADR-008-unified-logging.md).

## Context

ADR-008 sends the service's warnings and a few notices to stderr and to
unified logging. That answers "did something go wrong" and little else. To
find out why the service used a core for an hour, or why a notification did
not appear, a person needs to see what each step did, and to ask for it
without rebuilding attic or restarting the service.

The service already reloads its config when the config folder changes and
restarts only when the roots change. A setting that rides on that costs
nothing extra.

## Decision

Owner decisions, 2026-12-11: richer events at `info` and `debug`, one
config key, and a change that applies on reload.

- **Levels.** `Level` has five values in order of detail: `Error`,
  `Warning`, `Notice`, `Info`, `Debug`. A chosen level keeps its own messages
  and every one before it in that order.
- **Config.** `log_level = "notice"` (`error`, `warning`, `notice`, `info`
  or `debug`, any case). The default `notice` is what ADR-008 shipped, so
  nothing changes for anyone who does not set it. An unknown value is a
  config error that names the key and the choices, and the service keeps
  its last good config, as for any bad key.
- **One setting for both copies.** The level filters before either the
  stderr line or the system-log line is written. There is no separate switch
  for stderr or the system log.
- **Live.** `attic daemon` sets the level right after it loads the config,
  and `Service` sets it again each time it reloads. The state is one atomic in
  `kernel`.
- **New events, all without a folder name** (so their public and full text
  are the same, through `record_public`):
  - `info`: each applied batch (folders, in full, one level, removed,
    milliseconds), each notification sent, each config reload (roots and
    level), each reconcile (stored roots dropped, folders rescanned).
  - `debug`: each batch received (changes, last event id), folders due, the
    total that could be freed at each refresh, and why no notification was
    sent (threshold and daily cap).
- **macOS keeps what it keeps.** `syslog` at `info` shows in `log show
  --info`; at `debug` macOS does not store it by default, so `debug` lines
  reach the stderr file only. The README says so.

```mermaid
sequenceDiagram
  participant P as person
  participant C as config.toml
  participant S as service
  participant K as kernel record
  participant O as stderr and system log
  P->>C: log_level = "debug"
  C-->>S: folder change event
  S->>S: reload_config, set_log_level(Debug)
  S->>K: record Info config reloaded
  K->>O: kept, Info is within Debug
  S->>K: record Debug batch received
  K->>O: kept
  P->>C: log_level = "error"
  S->>S: reload_config, set_log_level(Error)
  S->>K: record Debug folders due
  K-->>S: dropped, past the level
```

```mermaid
stateDiagram-v2
  [*] --> Notice: process starts
  Notice --> Chosen: the daemon loads the config
  Chosen --> Chosen: the config reloads with a level
  Chosen --> Chosen: a bad config, the last good level stays
```

## Diagrams

- [kernel](../diagrams/contexts/kernel.md): the log and the level.

## Domain documents

- [Glossary](../glossary.md): log level.
- `crates/attic-core/src/kernel/log.rs`, `config.rs` and the `kernel` entry.
- README, "Config" and "Where things live".

## Consequences

- Someone chasing a problem sets `log_level = "debug"`, waits a few seconds
  and reads the log file, with no restart.
- One extra atomic load per `record` call, and `record` is called on events,
  not per file, so the scan and apply paths do not slow down.
- The level is process-wide. A second service in the same process would
  share it, which nothing does.
- `info` volume follows batches: a busy folder is coalesced to one batch a
  minute at most (ADR-005), so a day of use stays at hundreds of lines.
- Not built: separate levels for stderr and the system log, a switch to turn
  the system log off, key=value fields, per-phase timings, paths in the
  system log. Each was offered and left out by the owner for now.

## Alternatives considered

- **Read the level from an environment variable.** Needs a restart and a
  plist edit, and Homebrew's service file is generated.
- **Set the level only at start.** Simpler, but a person debugging would have
  to restart the service and lose the state they wanted to look at.
- **One level per context.** More control than the question needs.

## Open questions

None.

## Update 2026-12-18: `debug` stays in the log file

Issue #21 asked whether `debug` should reach the system log too, by moving
from `syslog(3)` to `os_log`. Decision: no, keep `syslog` and document it.
macOS holds `debug`-level messages in memory only, whichever API wrote them,
unless a logging profile turns persistence on, so `os_log` would not make
`log show` list them. What it would add is an FFI dependency and a second way
to write a line, to reach a stream (`log stream --level debug`) that the log
file already gives with `tail -f`. The usage guide now says how to follow the
file live. Revisit if attic ever ships an app bundle (clicking a notification
needs one anyway), where `os_log` comes with the territory.
