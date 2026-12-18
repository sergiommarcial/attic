# Using attic

A walk through attic from the first run to the config file and the logs. The
[README](../README.md) covers installing it and what it does in short; this
is how to use it day to day.

- [First run](#first-run)
- [Finding what takes the space](#finding-what-takes-the-space)
- [Cleaning with the Trash](#cleaning-with-the-trash)
- [Warnings](#warnings)
- [Deleting for good](#deleting-for-good)
- [Notifications](#notifications)
- [The config file](#the-config-file)
- [Logs](#logs)
- [Troubleshooting](#troubleshooting)

## First run

Install attic and start its background service (see the README), then run:

```sh
attic status
```

It tells you whether the service runs, when the last full scan finished, and
which folders attic could not read. The first scan of a large home folder
takes a few minutes. The app opens at once and shows the scan's progress at
the top until it is done.

> [!TIP]
> Give the `attic` binary Full Disk Access (System Settings, Privacy &
> Security). Without it macOS hides some folders, such as Mail and Messages,
> and attic leaves them out of the totals. Restart the service afterwards.

## Finding what takes the space

Run `attic`. The screen has two lists:

- **Largest folders**, biggest first. Press `s` to order them by how long
  since you last used them instead.
- **Could free ~N GB**, what attic suggests cleaning: big folders and files
  nobody has used for a while come first.

| Key | What it does |
|---|---|
| `↑` `↓` or `j` `k` | Move the cursor. |
| `Tab` | Switch between the two lists. |
| `Enter` | Open the selected folder. |
| `Backspace` or `Esc` | Go back. |
| `s` | Sort by size, or by least recently used. |
| `c` | Move the selected item to the Trash. |
| `D` | Delete the selected item for good (off by default). |
| `u` | List the folders attic could not read. |
| `q` | Quit. |
| `?` | Open the legend: these keys, the tags, and why "Could free" is an estimate. Any key closes it, and what was open (a confirmation too) comes back as it was. When you are typing a name to confirm a delete, `?` is just a character. |

### Reading the screen

- **`!`** on a suggestion: unsaved git work, a macOS library, or used in the
  last week. Cleaning it asks twice.
- **`rebuildable`**: its tool makes it again (build output, caches).
- **`untouched 2 years`**: how long since you last used it.
- **Could free**: the total of the suggestions. The Trash frees nothing until
  it is emptied, and local Time Machine snapshots can keep deleted space for a
  while.
- **(beta)** after a folder's name in a confirmation: the names and hints for
  well-known folders may change in a minor release.

On a narrow terminal the app keeps the path readable first. The columns beside
it give way in order: the word "untouched", then the `rebuildable` tag, then
the age (the `!` and the size stay). The banner and the key hints wrap instead
of being cut off, and the disk line drops its bar when it would not fit.

Sizes are what the disk really allocates, not what Finder's "Get Info" adds
up, and they follow the disk within a few seconds. A folder that keeps
changing, such as a build in progress, can trail by up to a minute.

## Listing from a script

`attic suggest` prints the list without opening the app: one line per
item, with its size, how long since you used it, its path and the same tags
the app shows. Add `--json` to feed another program, `--explain` to see the
score each item was ranked by and why the biggest other candidates were
left out (a folder that is mostly one big file defers to it, for example), and
`--limit 5` for fewer items. It only reads
the database, so it is safe to run from a cron job or a shell prompt. The
README's Scripting section lists the JSON fields.

## Cleaning with the Trash

Select an item and press `c`. attic shows its path and size and asks you to
press `y`. Any other key cancels. The item then goes to the Trash through
Finder, so **Put Back** works, and it disappears from the list.

> [!NOTE]
> Moving to the Trash frees no space until you empty the Trash. The number
> next to "Could free" is an estimate for that reason, and Time Machine's
> local snapshots can keep deleted data for a while too. When the disk holds
> some, a line under the number says how many and how old the oldest is. It
> comes from `tmutil` and gives no size. attic never thins them: that deletes
> backup points.

attic never moves your home folder, a scan root or a standard home folder
such as `~/Documents` whole. Open it with `Enter` and clean what is inside.

The first time, macOS may ask whether attic can control Finder. Say yes.

## Warnings

Some items carry a `!`. Cleaning one asks for `y` twice:

- a git repository with uncommitted changes, a stash, or commits that no
  remote has, or a folder inside a repository with changed or untracked files;
- a macOS library: Photos, Mail, Messages, or something inside one;
- something you used in the last week.

Build output and caches that their tools rebuild (`target/`, `node_modules`,
`.venv`, `~/Library/Caches`) are marked rebuildable. git cannot tell other
ignored files you may care about, such as a `.env` or a local database, from
build output, so cleaning a whole repository does not warn about them.

Well-known folders of other tools (Xcode's `DerivedData`, simulators, and the
Cargo, npm, Gradle, Maven, Homebrew, CocoaPods, pip and uv caches) are named in
`attic suggest` and in the confirmation, with a hint. The names come from a
table in attic; cleaning is the same Trash move as for any other folder.

## Deleting for good

> [!CAUTION]
> **Deleting for good cannot be undone.** Nothing goes to the Trash and
> "Put Back" does not exist for it. The only way back is a backup such as
> Time Machine.

Use it when you need the space now and you are sure.

### Turn it on

In `~/.config/attic/config.toml`:

```toml
allow_permanent_delete = true
```

Then quit and start the app again: it reads this setting at start. Until you
do, pressing `D` only shows a message that says how to turn it on, and `c` is
unchanged. To turn it off again, set it to `false` or remove the line, and
restart the app.

### Delete something

1. Select the item and press `D`.
2. attic shows the path, the size, the number of files and any warnings, and
   says that it does not go to the Trash.
3. Type the item's name, the last part of its path (`target`, `old-project`),
   exactly. Enter does nothing until it matches. `Backspace` fixes a typo.
   `Esc` cancels.
4. Press Enter. The item is gone, and the message tells you what was
   deleted.

> [!IMPORTANT]
> `D` refuses, with the reason on screen, for:
>
> - a top-level folder (a scan root, your home folder, `~/Documents` and the
>   other standard home folders);
> - a system or applications path and everything inside it: `/System`,
>   `/usr`, `/bin`, `/sbin`, `/private`, `/Library`, `/cores`,
>   `/Applications`, `/opt`, `~/Applications`, and `/Users` and `/Volumes`
>   themselves;
> - anything outside the folders attic has scanned, or that attic does not
>   list;
> - a symlink;
> - a git repository with unsaved work: commit or push it first, or use `c`.
>
> `c` has looser rules, so you can still move an app out of `/Applications`
> to the Trash and put it back later.

A symlink inside a folder you delete is removed, never followed, so what it
points at is untouched. A very large folder shows a counter
while it goes (files removed of about how many). Esc stops it: what was already
removed stays removed, the rest is still there, and the ledger gets a second
`stopped` line with how many files went and how many there were.

### The record

Every delete for good is written to `~/Library/Logs/attic/deletions.log`
before it happens: the time, the path, the number of files and the bytes, one
line each. If attic cannot write that line, it deletes nothing. When the file
reaches 1 MiB (about five thousand deletes) attic moves it to
`deletions.log.1`, replacing the older copy there, so about two files of
history are kept. Copy `deletions.log.1` somewhere else if you want the
older record. The system log also gets a line with the file count and the
size, without the path.

## Notifications

The background service sends at most one notification a day, once the space
you could free reaches 5 GB and has grown by 5 GB since the last one (or since
you last cleaned up). Clicking it does nothing yet: run `attic` to review.
Set `notify_max_per_day = 0` to turn them off.

## The config file

`~/.config/attic/config.toml` is optional. Every key has a default:

```toml
roots = []                      # folders to scan besides your home folder
excludes = []                   # folders never scanned or suggested
min_file_size = "500MB"         # the smallest file listed on its own
notify_threshold = "5GB"        # how much could be freed before a notification
notify_max_per_day = 1          # 0 turns notifications off
log_level = "notice"            # error, warning, notice, info or debug
allow_permanent_delete = false  # true lets D delete for good
```

Sizes take `kB`, `MB`, `GB` or `TB` (decimal, as Finder counts) or a plain
number of bytes. Paths may start with `~`. An unknown key or a bad value is
an error: the service keeps the last good config and says why in its log.

The service picks up a change on its own, with no restart: new roots are
scanned, removed roots and newly excluded folders are dropped, and a new
`log_level` applies at once. The one exception is `allow_permanent_delete`,
which the app reads when it starts.

## Logs

The service writes to two places.

**The log file.** `~/Library/Logs/attic/` (with Homebrew,
`$(brew --prefix)/var/log/attic.log`). It has the full lines, with folder
paths. A rescan that takes 0.2 seconds or more is logged with its path, so a
folder that keeps the service busy shows up here.

**The system log.** The same events, without any folder name, in macOS
unified logging. Read them in Console.app, or in a terminal:

```sh
/usr/bin/log show --last 1h --predicate 'process == "attic"'
```

(Use the full path: `log` is a builtin in zsh.)

`log_level` decides how much is written:

| Level | Adds |
|---|---|
| `error` | Only failures. |
| `warning` | Slow rescans, lost file system events, a bad config, a failed notification. |
| `notice` | The default. The service starting, the first scan finishing, a restart. |
| `info` | Each applied batch, each notification sent, each config reload. Add `--info` to `log show`. |
| `debug` | Why nothing was done: batches received, folders due, why no notification. |

> [!NOTE]
> macOS does not keep `debug` messages from `syslog`, so `debug` lines reach
> the log file only. To investigate a problem, set `log_level = "debug"`, wait
> a few seconds and read the file, or follow it live with
> `tail -f ~/Library/Logs/attic/*.log`. No restart is needed.

## Troubleshooting

| You see | What to do |
|---|---|
| "The background service isn't running." | Run `attic install`, or `brew services start attic` with Homebrew. |
| "No scan yet." | The service has not finished its first scan. Wait, or run `attic scan` if you do not use the service. |
| "N folders could not be read" | Give the binary Full Disk Access, restart the service, and press `u` to see which. |
| The totals look low | The same cause: folders attic could not read are left out. |
| `attic scan` refuses to run | The service keeps the database current already. See `attic status`. |
| Something missing from the list | Check `excludes` and `min_file_size`, and that its folder is under your home or a root. |
| A notification never comes | The total may be under `notify_threshold`, or `notify_max_per_day` is 0. Set `log_level = "debug"` and read the log file. |

To remove attic and its data, see "Uninstall" in the README.
