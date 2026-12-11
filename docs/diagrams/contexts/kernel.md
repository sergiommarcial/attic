# kernel

What every context shares and nothing more: configuration, paths, units and
the clock, and the error type. It depends on no context and owns no data.

```mermaid
flowchart LR
  config["config: Config, load_config, reload_config, roots"]
  paths["paths: Paths"]
  units["units: human, age, now"]
  error["error: AtticError, Result"]
  config --> paths
  config --> units
  config --> error
  paths --> error
```

`Config` is `~/.config/attic/config.toml` (`roots`, `excludes`,
`min_file_size`, `notify_threshold`, `notify_max_per_day`), unknown keys
refused. `load_config` and `reload_config` add attic's own folder and
`~/.Trash` to the excludes: they churn or are on their way out. `roots` joins
the home folder and the configured roots without repeats or nested ones.
