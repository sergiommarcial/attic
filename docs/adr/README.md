# Architecture decisions

| ADR | Decision | Status |
|---|---|---|
| [ADR-001](ADR-001-store-and-events.md) | One SQLite store kept current from FSEvents, disk read before each short write | Accepted |
| [ADR-002](ADR-002-fsevents-ffi.md) | FSEvents through a few lines of our own FFI | Accepted |
| [ADR-003](ADR-003-suggestion-selection.md) | How suggestions are picked and counted | Accepted |
| [ADR-004](ADR-004-releases-and-homebrew.md) | Tag-driven releases; CI writes the Homebrew formula into a public tap | Accepted |
| [ADR-005](ADR-005-coalescing-rescans.md) | Rescans of a busy folder are coalesced: once it is quiet, or once a minute | Accepted |
| [ADR-006](ADR-006-stat-on-worker-threads.md) | File metadata is read on the walker's worker threads, not in the consuming loop | Accepted |
| [ADR-007](ADR-007-domain-contexts.md) | `attic-core` is split into domain contexts with one public entry each, enforced by a test | Accepted |
| [ADR-008](ADR-008-unified-logging.md) | The service also writes to macOS unified logging through `syslog(3)`, without folder names | Accepted |
| [ADR-009](ADR-009-log-levels-from-the-config.md) | `log_level` in the config picks how much the service logs, applied on reload | Accepted |
| [ADR-010](ADR-010-permanent-delete.md) | `D` deletes for good behind a config switch, a typed name, refusals and a ledger | Accepted |
| [ADR-011](ADR-011-local-snapshot-notice.md) | The app and `attic suggest` say when local Time Machine snapshots may hold deleted space; attic never thins them | Accepted |
| [ADR-012](ADR-012-known-junk-catalog.md) | A table of well-known cache and build folders names and labels suggestions; attic never runs the tools' own commands | Accepted |
