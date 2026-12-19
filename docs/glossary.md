# Glossary

One word per concept, used the same way in code, docs and conversation.
Add a line when you add a concept.

| Term | Meaning | Context |
|---|---|---|
| entry | A row in the store: one folder, or one file at or above `min_file_size`. | inventory |
| folder total | The size and file count of everything below a folder, kept on the folder's own row. | inventory |
| root | A folder the user asked attic to watch (`roots` in the config). | kernel |
| exclude | A path below a root that attic never scans (`excludes`, plus attic's own folder and the Trash). | kernel |
| batch | The folders FSEvents reported together, plus the last event id. | inventory |
| applied batch | A batch the store has taken; each one bumps a counter the app watches. | inventory |
| resume point | The event id the daemon replays from after a restart; a floor, never ahead of the oldest pending folder. | inventory |
| pending folder | A changed folder not yet rescanned. | watching |
| quiet | A pending folder nothing touched for 5 seconds; it comes due. | watching |
| candidate | An entry big enough to be worth suggesting, before picking. | suggestions |
| beta | A feature marked `(beta)`: its output may change in a minor release, with a note in the release notes. Today: `attic suggest --json`, `--explain` and the known-junk labels. Listed in `tui/help.rs`; ends by the rule in CLAUDE.md. | binary (`attic`) |
| bottle | A prebuilt tarball of the installed files that Homebrew downloads instead of compiling. Built per macOS runner in `bottle.yml`, uploaded to the release, listed in the formula's `bottle do` block. Systems without one build from source. | release (ADR-004) |
| legend | The `?` screen: the keys, the tags on a suggestion's row and why "Could free" is an estimate. Built from the tables in `tui/help.rs`, which also build the footer hint. | binary (`attic`) |
| known junk | A well-known cache or build folder of another tool (Xcode `DerivedData`, `~/.cargo/registry`, ...), named in a table in `suggestions`. attic labels it and hints at the tool's own command, and never runs it. | suggestions |
| local snapshot | An APFS snapshot of the disk (Time Machine's or macOS's own). Deleted files keep their space until the snapshots holding them are thinned, so attic says how many exist and how old the oldest is, and never thins one. | suggestions |
| probe | A check of recent use (Spotlight date, git state) run on a pick only. | suggestions |
| suggestion | A picked candidate, with its score and any warning. | suggestions |
| pick | A candidate chosen for the list, after deferring to children and skipping nested ones. | suggestions |
| nested item | An item inside a pick; shown under it, not counted twice. | suggestions |
| protected path | A root, the home folder or a standard home folder: never suggested, never cleaned. | suggestions |
| public line | The version of a log message that goes to the system log: counts and timings, never a folder name or an error that may quote one. The full line goes to stderr. | kernel |
| log level | How much the service logs: `error`, `warning`, `notice` (default), `info` or `debug`, set by `log_level` in the config. A level keeps its own messages and every one before it. | kernel |
| trash | Moving a path to the macOS Trash through Finder, after a confirmation. | cleanup |
| system path | A macOS system folder, `/Applications` or `~/Applications` or what is inside one (and `/Users` and `/Volumes` themselves): never deleted for good, though `c` may still move an app to the Trash. | cleanup |
| permanent delete | Deleting a path for good with `D`, after the name is typed, when `allow_permanent_delete` is on. No Trash. | cleanup |
| deletions ledger | `~/Library/Logs/attic/deletions.log`: one line per permanent delete, written before the delete. Rotated to `deletions.log.1` at 1 MiB. | cleanup |
| baseline | The total at the last notification; the next one fires when the total grows by the threshold over it. | alerts |
