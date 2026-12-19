# attic

[![ci](https://github.com/sergiommarcial/attic/actions/workflows/ci.yml/badge.svg)](https://github.com/sergiommarcial/attic/actions/workflows/ci.yml)
[![release](https://img.shields.io/github/v/release/sergiommarcial/attic)](https://github.com/sergiommarcial/attic/releases/latest)
[![license: MIT](https://img.shields.io/github/license/sergiommarcial/attic)](LICENSE)
[![platform: macOS](https://img.shields.io/badge/platform-macOS-lightgrey)](#install)
[![rust 1.96+](https://img.shields.io/badge/rust-1.96%2B-orange)](Cargo.toml)
[![homebrew](https://img.shields.io/badge/homebrew-sergiommarcial%2Fattic-fbb040)](https://github.com/sergiommarcial/homebrew-attic)

attic shows where your Mac's disk space went and helps you get it back. It
lists the largest and least recently used folders and files, suggests what
to clean, and moves what you pick to the Trash. Everything stays on your
machine: attic makes no network requests.

> [!TIP]
> New here? [docs/usage.md](docs/usage.md) walks through using attic, from the
> first run to the config file and the logs.

It has two parts in one binary:

- a background service (`attic daemon`) that launchd starts at login. It
  scans your home folder once, then follows macOS file system events to
  stay current, and sends a notification when there is something worth
  cleaning.
- a terminal app (`attic`) that reads what the service found, so it opens
  instantly.

macOS only.

## What it looks like

The paths and sizes below are made up; the screens are the real ones.

**Find what takes the space.** The app opens at once, lists the largest
folders and lets you open them. `Tab` jumps to what attic suggests cleaning.

![Opening attic, browsing the largest folders, then the suggestions](docs/media/1-find-what-takes-space.gif)

**Clean up, with one confirmation.** `c` asks first, and the item goes to the
Trash through Finder, so "Put Back" works.

![Moving a node_modules folder to the Trash and the total dropping from 47 GB to 44 GB](docs/media/2-clean-up-safely.gif)

**Work that exists nowhere else gets a warning.** A git repository with
unpushed work asks twice, and any key but `y` cancels.

![Cleaning a git repository with unpushed work asks for two confirmations, then is cancelled](docs/media/3-warns-before-losing-work.gif)

**Delete for good, when you ask for it.** `D` is off until you set
`allow_permanent_delete = true`. It asks you to type the item's name, and
there is no Trash and no "Put Back". A long delete shows a counter, and `Esc`
stops it.

![Deleting a node_modules folder for good by typing its name, watching the counter, and the total dropping from 47 GB to 44 GB](docs/media/5-deletes-for-good.gif)

> [!CAUTION]
> Deleting for good cannot be undone. See [Deleting for good](#deleting-for-good).

**It tells you when there is something to clean.** The background service
sends at most one notification a day. Run `attic` to review.

![A notification saying about 28 GB could be freed, then the app listing it](docs/media/4-notices-in-the-background.gif)

## Install

With Homebrew:

```sh
brew tap sergiommarcial/attic
brew trust sergiommarcial/attic   # Homebrew asks you to trust third-party taps
brew install sergiommarcial/attic/attic
brew services start attic         # the background service, now and at login
```

On an Apple Silicon Mac with macOS 15 or later, Homebrew downloads a prebuilt
bottle. Anything else (an Intel Mac, macOS 14 or older, or a release whose bottle
failed to build) builds from source, which takes a few minutes and installs
Rust first. With a Homebrew install, `attic install` refuses and points to
`brew services`, so the service never runs twice.

From a clone of this repo:

```sh
make install          # builds and installs attic into ~/.cargo/bin
attic install         # starts the background service, now and at login
```

Then give the binary Full Disk Access (System Settings, Privacy & Security,
Full Disk Access): `~/.cargo/bin/attic`, or with Homebrew the path `attic
status` shows. Grant it again after each `brew upgrade attic`. Without it,
macOS hides some folders (Mail, Messages, parts of `~/Library`); attic lists
the ones it could not read in `attic status` and in the app (press `u`), and
leaves them out of the totals. After granting access, restart the service
(`attic install` again, or `brew services restart attic`): it rereads those
folders. Rebuilding the binary can drop the grant, so re-check it after
`make install`.

The first scan of a large home folder takes a few minutes. The app shows its
progress.

## Commands

| Command | What it does |
|---|---|
| `attic` | The terminal app. |
| `attic status` | Whether the service runs, when the last full scan finished, and which folders could not be read. |
| `attic suggest` | Prints what attic suggests cleaning, without the terminal app. `--json` for scripts, `--explain` for the rank scores, `--limit N`. See [Scripting](#scripting). |
| `attic scan` | A full scan in the foreground, for use without the service (it refuses while the service runs). |
| `attic install` / `attic uninstall` | Start the service at login, or stop and remove it. |
| `attic daemon` | The service itself; launchd runs it. |

In the app: `↑`/`↓` (or `j`/`k`) move, `Tab` switches between the two lists,
`Enter` opens a folder, `Backspace` goes back, `s` sorts by size or by least
recently used, `c` moves the selected item to the Trash, `D` deletes it for
good, `u` lists the folders attic could not read, `q` quits, and `?` opens a
one-screen legend of the keys and the tags (any key closes it).

> [!WARNING]
> `D` is off by default and cannot be undone. Read
> [Deleting for good](#deleting-for-good) before turning it on.

## What it suggests

Every folder and every file of at least 500 MB is a candidate. They are
ranked by size, weighted by how long since you last used them (Spotlight's
"last used" date, or the newest change inside when Spotlight doesn't know),
so a big folder nobody has opened in months comes first. Your home folder,
the scan roots and the standard home folders (`~/Documents`, `~/Library` and
so on) are never suggested or cleaned whole, though things inside them are.
When most of a folder's size sits in one subfolder, the subfolder is
suggested instead, and a folder you used this week gives way to the old
things inside it. The Trash and attic's own folder are never scanned.

Some suggestions carry a `!`: a git repository with uncommitted, stashed or
unpushed work (on any branch, or changes inside the folder when it sits in a
repository), a macOS library (Photos, Mail, Messages), or something used in
the last week. Cleaning one of those asks twice. Build output and caches that their
tools rebuild (`target/` folders, `node_modules`, `.venv`, `~/Library/Caches`)
are tagged `rebuildable`, and so is anything inside them. git can't tell other ignored files you may care
about (a `.env`, a local database) from build output, so cleaning a whole
repository doesn't warn about them.

attic also knows the names of some folders that other tools keep in your home
folder: Xcode's `DerivedData` and device support files, simulator data, and
the downloads and caches of Cargo, npm, Gradle, Maven, Homebrew, CocoaPods,
pip and uv. A suggestion that is one of them, or inside one, shows what it is
("Xcode build output") in `attic suggest` and in the confirmation before you
clean it, with a short hint, such as the tool's own command (`brew cleanup`).
Most are tagged `rebuildable`; simulators are named but not tagged, because
they hold each simulated device's apps and data. attic never runs those
commands, and cleaning still moves things to the Trash. A tool set up to keep
its folder somewhere else is not recognized.

"Could free" is the total of the suggestions shown. Moving things to the
Trash frees nothing until the Trash is emptied, and Time Machine's local
snapshots can hold deleted data for a while, so the number is an estimate.
When the disk holds local snapshots, the app and `attic suggest` say so under
the number, with how many there are and how old the oldest is. attic asks
`tmutil` for that, read only, and never thins a snapshot: that deletes backup
points, so it is yours to do (`tmutil thinlocalsnapshots`, or let macOS do it
when space runs short). The notice gives no size, because nothing reports how
much space a snapshot holds.

By default attic only moves things to the Trash, through Finder, so Finder's
"Put Back" works. The first time, macOS may ask whether attic can control
Finder. The background service never deletes anything.

### Deleting for good

Moving to the Trash frees nothing until you empty it. If you want the space
now, `D` deletes the selected item for good. It is off until you turn it on.

> [!CAUTION]
> **Deleting for good cannot be undone.** Nothing goes to the Trash, so
> "Put Back" does not exist for it. The only way back is a backup, such as
> Time Machine. Use `c` unless you are sure.

To turn it on, set `allow_permanent_delete = true` in the config and restart
the app. Until then `D` only tells you how to turn it on, and `c` is
unchanged. The background service never deletes anything, with or without it.

With it on, `D` shows the path, its size and file count, and asks you to type
the folder's or file's name before anything happens. Enter on its own does
nothing, and `Esc` cancels.

> [!IMPORTANT]
> `D` refuses, and says why, for:
>
> - a top-level folder: a scan root, your home folder, `~/Documents` and the
>   other standard home folders;
> - a system or applications path, and everything inside it: `/System`,
>   `/usr`, `/bin`, `/sbin`, `/private`, `/Library`, `/cores`,
>   `/Applications`, `/opt` and `~/Applications`, and `/Users` and `/Volumes`
>   themselves;
> - anything outside the folders attic has scanned, or that attic does not
>   list;
> - a symlink;
> - a git repository with unsaved work (uncommitted changes, a stash, or
>   commits no remote has).

`c` follows its own, looser rules, so it can still move an app out of
`/Applications` to the Trash, and "Put Back" brings it back. A symlink inside
what you delete is removed, never followed.

> [!NOTE]
> Every delete for good is first written to `~/Library/Logs/attic/deletions.log`
> with its time, path and size. If that file can't be written, nothing is
> deleted. At 1 MiB (about five thousand deletes) the file is moved to
> `deletions.log.1`, replacing the older copy, so about two files of history
> are kept; copy `.1` elsewhere if you want the older record. The system log
> gets a line with the file count and size, without the path.

A very large folder shows a counter while it goes (files removed of about how
many), and Esc stops it. What was already removed stays removed, the rest is
still there, and the ledger gets a second line saying how far it got.

## Scripting

`attic suggest` prints the same list the app shows under "Could free", read
from the database the service keeps, so it answers at once and never writes
to it. It checks git and Spotlight for the items it lists, like the app.

```sh
attic suggest                 # one line per item: size, idle time, path, tags
attic suggest --explain       # adds each item's rank score, and what was left out and why
attic suggest --limit 5 --json | jq '.items[].path'
```

A `!` before the path marks anything that carries a warning, and the line
ends with the tags the app shows: `!unsaved-repo`, `!library-bundle`,
`!recently-used` and `rebuildable`. Items listed under another one (indented)
are already counted in its size.

`--json` prints one document: `total` (bytes) and `items`, each with `path`,
`kind` (`dir` or `file`), `size` (bytes), `idle_days`, `rebuildable`,
`warnings` (`unsaved_repo`, `library_bundle`, `recently_used`) and `nested`
(the same shape). `local_snapshots` (`count`, `oldest_days`) is there only
when the disk holds local snapshots. `known` (`label`, `hint`) is there for a
well-known folder. A path that is not valid UTF-8 also carries
`path_bytes_hex`. `--explain` adds `score` to each item and a `skipped` list
of the biggest candidates that were left out: `path`, `size`, `reason` and,
when the reason points at another path, `related_path`. Reasons are
`unreadable`, `protected`, `defers_to_child`, `used_recently_and_holds_older`,
`contains_pick`, `nested_full` and `beyond_limit`. The text form lists the ten
biggest under "Not suggested".

> [!NOTE]
> **Beta.** `--json` and `--explain` are marked beta: the JSON format may gain
> fields in any release, and a field is renamed or removed only with a note in
> the release notes, until 1.0. The labels and hints for well-known folders
> (see "What it suggests") are beta too: the table may gain, lose or rename
> entries in a minor release. A feature leaves beta in the first release after
> it has shipped for two minor versions with no breaking change, or at 1.0.

It exits 1, and says so on stderr, when no scan has finished yet (see
`attic status`). Nothing to suggest is not an error.

## Notifications

The service sends at most one notification a day, once the space you could
free reaches 5 GB and has grown by 5 GB since the last notification (or since
you last cleaned up). Clicking it does nothing yet; run `attic` to review.

The service waits for a changing folder to go quiet before it reads it again,
so sizes can trail the disk by about 5 seconds, and by up to a minute for a
folder that never stops changing (a build in progress, say).

## Performance

Checking a suggestion for unsaved git work is the only part of attic that
shells out, and it runs for the suggestions shown, not for every file (the
app keeps the answer for 5 minutes, and the service never does it). Times are
medians of 15 runs on one Mac, on synthetic repos in a temp folder, measured
with `make bench BASE=v0.1.0` (see `benches/compare.py`): both versions run
alternately, each measurement a fresh process. Each `git` call costs about
7 ms, so the figures are mostly a count of calls. A new column is added at
each release that changes these numbers.

| Check for one suggestion | 0.1.0 | 0.2.0 | 0.3.0 | 0.4.0 | 0.5.0 |
|---|---|---|---|---|---|
| **Typical:** project, 2k files, 10 branches, clean | 42.6 ms | 50.8 ms | 40.0 ms | 41.4 ms | 38.4 ms |
| **Typical:** same project, one untracked file | 13.1 ms | 13.1 ms | 9.8 ms | 66.0 ms | 9.6 ms |
| **Typical:** ignored `node_modules` (10k files) inside a repo | 14.1 ms | 23.0 ms | 17.6 ms | 17.5 ms | 17.2 ms |
| **Typical:** folder holding 5 clean projects | 204 ms | 241 ms | 195 ms | 208 ms | 184 ms |
| **Typical:** plain folder, 500 files, no repo | 0.5 ms | 0.4 ms | 0.3 ms | 0.3 ms | 0.3 ms |
| Stress: clean repo, 20k files | 75.3 ms | 85.7 ms | 55.7 ms | 56.9 ms | 55.7 ms |
| Stress: dirty repo, 20k files | 80.7 ms | 80.8 ms | 48.3 ms | 48.2 ms | 48.1 ms |
| Stress: clean repo, 300 branches, 1000 commits | 34.9 ms | 61.0 ms | 35.8 ms | 35.4 ms | 34.1 ms |
| Stress: clean repo, 1000 branches, 300 commits | 29.0 ms | 71.7 ms | 53.6 ms | 56.2 ms | 52.9 ms |
| Stress: folder holding 40 clean repos | 2.2 s | 2.8 s | 1.5 s | 1.6 s | 1.4 s |
| Stress: 100k files, no repo | 67.2 ms | 67.8 ms | 46.7 ms | 46.6 ms | 46.7 ms |
| Stress: folder inside a repo, 20k untracked files | 13.8 ms | 24.8 ms | 17.6 ms | 17.5 ms | 17.3 ms |
| Stress: clean tracked folder inside a repo | 0.1 ms | 11.0 ms | 8.4 ms | 8.5 ms | 8.1 ms |

The "inside a repo" rows are new work: 0.1.0 never looked at the repository
around a suggestion, so its column is the directory walk alone (0.1 ms is
process noise). The method and the reasoning are in
[ADR-003](docs/adr/ADR-003-suggestion-selection.md).

## Config

`~/.config/attic/config.toml` is optional. Every key has a default:

```toml
roots = []                  # folders to scan besides your home folder, e.g. ["/Volumes/Data"]
excludes = []               # folders never scanned or suggested, e.g. ["~/Music/Logic"]
min_file_size = "500MB"     # the smallest file that is listed and suggested on its own
notify_threshold = "5GB"    # how much could be freed before a notification
notify_max_per_day = 1      # 0 turns notifications off
log_level = "notice"        # error, warning, notice, info or debug: how much the service logs
allow_permanent_delete = false  # true lets D delete for good, with no Trash
```

> [!WARNING]
> `allow_permanent_delete = true` turns on a delete that cannot be undone.
> See [Deleting for good](#deleting-for-good). The app reads it when it
> starts, so restart the app after changing it.

Sizes take `kB`, `MB`, `GB` or `TB` (decimal, as Finder counts) or a plain
number of bytes. The service picks up changes on its own: new roots are
scanned, removed roots and newly excluded folders dropped, and a new
`log_level` applies at once, with no restart.

## Scan speed

A scan reads every folder and file once. The first scan of a large home folder
takes the longest; after that the service only rescans what changed. Times are
medians of 15 runs on one Mac, warm cache, on synthetic trees in a temp
folder, measured the same way as above. A cold disk is slower and gains less.

| Scan | 0.1.0 | 0.2.0 | 0.3.0 | 0.4.0 | 0.5.0 |
|---|---|---|---|---|---|
| **Typical:** project, 3k files | 5.5 ms | 3.5 ms | 3.0 ms | 3.1 ms | 3.0 ms |
| **Typical:** home-like tree, 146k files | 456 ms | 187 ms | 162 ms | 162 ms | 161 ms |
| Stress: home-like tree, every file a row | 401 ms | 202 ms | 166 ms | 169 ms | 165 ms |
| Stress: 400 folders, 8k files | 21.2 ms | 11.2 ms | 9.6 ms | 9.6 ms | 9.4 ms |
| Stress: one folder, 100k files | 270 ms | 283 ms | 214 ms | 208 ms | 214 ms |

The 0.3.0 column is a separate run (`make bench BASE=v0.2.0`, 15 runs, the
machine quieter than for the older columns), so compare 0.3.0 with 0.2.0
only through the same run: 0.3.0 took 0.98 to 1.03 times the 0.2.0
time on every row, in scan, probe and store. The 0.3.0 code (system logging,
permanent delete, the move into domain contexts) did not change speed. The
store scenarios, which the older columns never covered, run at the same
speed in both versions (rewriting a 3k-entry project 20 times: 123 ms in both).

The 0.4.0 column is another run (`make bench BASE=v0.3.0`, 15 runs), so
compare it with 0.3.0 only through that run: 0.4.0 took 0.94 to 1.02 times the
0.3.0 time on every row in scan, probe, store and the new suggest scenarios.
Across runs the machine varies: in this run 0.3.0 itself measured 65.8 ms on
"same project, one untracked file", against 9.8 ms in the column above, so
read that row as unchanged, not as a slowdown. What 0.4.0 added (`attic
suggest`, progress and stop for permanent delete, the ledger rotation) does
not touch the scan, the probe or the store. Deleting for good walks the tree
itself now: 1.08 times `remove_dir_all` on 100k files, 0.95 on a 3k-file
project ([ADR-010](docs/adr/ADR-010-permanent-delete.md)).

The 0.5.0 column is one more run (`make bench BASE=v0.4.0`, 15 runs). 0.5.0
took 0.97 to 1.01 times the 0.4.0 time on every row in scan, probe, store and
suggest. What 0.5.0 added (the local snapshot notice, the known-folder labels,
the `?` legend, and the `rusqlite` 0.44 bump) does not change those paths. The
snapshot check runs `tmutil` once per 5 minutes in the app and never in the
scan, the service or `attic suggest`.

The speedup comes from reading file sizes on the walker's worker threads
([ADR-006](docs/adr/ADR-006-stat-on-worker-threads.md)). CPU time goes up by
about a fifth, and a single huge folder doesn't get faster.

## Files

- `~/Library/Application Support/attic/attic.db`: what the scans found.
  Deleting it makes the next start rescan.
- `~/Library/LaunchAgents/local.attic.daemon.plist`: the service's launchd
  entry, written by `attic install` (Homebrew's is `sh.brew.attic.plist`,
  or `homebrew.mxcl.attic.plist` before Homebrew 7, written by `brew
  services`).
- `~/Library/Logs/attic/`: the service's output (Homebrew:
  `$(brew --prefix)/var/log/attic.log`). A rescan of a folder that takes
  0.2 seconds or more is logged with its path, and so is a full rescan after
  macOS lost file system events, so a folder that keeps the service busy
  shows up there.
- `~/Library/Logs/attic/deletions.log`: one line for every delete for good,
  written before it happens. At 1 MiB it becomes `deletions.log.1`.
- The system log: the service also writes its warnings and a few notices
  (started, first scan done, restarting, config problems) to macOS unified
  logging, without folder names. Read them in Console.app, or with
  `log show --last 1h --predicate 'process == "attic"'`. The log file above
  keeps the full lines. `log_level` (see Config) picks how much: `notice`
  is the default, `info` adds each applied batch, each notification sent and
  each config reload (add `--info` to `log show`), and `debug` adds why
  nothing was done.

> [!NOTE]
> `debug` lines go to the log file only: macOS does not keep debug messages
> from `syslog`.

## Uninstall

With Homebrew: `brew services stop attic`, `brew uninstall attic`,
`brew untap sergiommarcial/attic`, then remove the data folders below and
`$(brew --prefix)/var/log/attic.log`. Otherwise:

```sh
attic uninstall
rm -rf ~/Library/Application\ Support/attic ~/Library/Logs/attic ~/.config/attic
cargo uninstall attic
```

> [!NOTE]
> `~/Library/Logs/attic` also holds `deletions.log` and `deletions.log.1`, the
> record of anything you deleted for good. Keep them if you want the record.

## Development

`make help` lists the targets; `make ci` runs formatting, clippy, the tests,
the release script tests, the demo and benchmark checks, actionlint,
shellcheck, cargo-deny and cargo-machete (`make install-tools` installs the
tools). GitHub Actions runs the same checks on every push and pull request.
Tests never touch your real home folder or Trash. Design decisions are in
`docs/adr/`.

The demos at the top of this page are drawn by `scripts/demos/` from made-up
data. `make check-demos` (part of `make ci`) fails when a demo's text no
longer matches the app, and `make demos` redraws them (macOS, needs
ImageMagick and ffmpeg).

`make bench` measures speed on synthetic trees in a temp folder, and
`make bench BASE=origin/main` compares the current code against another git
ref, printing a markdown table (see `benches/compare.py`). It takes a few
minutes.

### Releasing

Bump `version` in `Cargo.toml` and run `cargo check` so `Cargo.lock` follows.
Run `make bench BASE=<previous tag>` and turn the performance tables above
into a column for the new version. Merge all of that as a pull request, then
push a tag `vX.Y.Z` matching the version. The release workflow checks the tag,
runs the checks, creates the GitHub release and updates the formula in
[homebrew-attic](https://github.com/sergiommarcial/homebrew-attic).

## Contributing and security

See [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request. To
report a vulnerability, follow [SECURITY.md](SECURITY.md) instead of opening
a public issue.

## License

MIT, see [LICENSE](LICENSE).
