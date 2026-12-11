# kernel

What every context shares and nothing more: configuration, paths, units and
the clock, and the error type. It depends on no context and owns no data.

```mermaid
flowchart LR
  config["config: Config, load_config, reload_config, roots"]
  paths["paths: Paths"]
  units["units: human, age, now"]
  error["error: AtticError, Result"]
  log["log: Level, record, set_log_level, enable_system_log"]
  config --> paths
  config --> units
  config --> error
  config --> log
  paths --> error
```

`Config` is `~/.config/attic/config.toml` (`roots`, `excludes`,
`min_file_size`, `notify_threshold`, `notify_max_per_day`), unknown keys
refused. `load_config` and `reload_config` add attic's own folder and
`~/.Trash` to the excludes: they churn or are on their way out. `roots` joins
the home folder and the configured roots without repeats or nested ones.

`record(level, full, public)` ([ADR-008](../../adr/ADR-008-unified-logging.md))
writes the full line to stderr, which launchd keeps in
`~/Library/Logs/attic`, and, in the daemon only, the public line to
`syslog(3)`, so macOS unified logging has it. The public line never names a
folder. A message past the `log_level` from the config is dropped before
either copy is written ([ADR-009](../../adr/ADR-009-log-levels-from-the-config.md)).
