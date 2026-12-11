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
| probe | A check of recent use (Spotlight date, git state) run on a pick only. | suggestions |
| suggestion | A picked candidate, with its score and any warning. | suggestions |
| pick | A candidate chosen for the list, after deferring to children and skipping nested ones. | suggestions |
| nested item | An item inside a pick; shown under it, not counted twice. | suggestions |
| protected path | A root, the home folder or a standard home folder: never suggested, never cleaned. | suggestions |
| trash | Moving a path to the macOS Trash through Finder, after a confirmation. | cleanup |
| baseline | The total at the last notification; the next one fires when the total grows by the threshold over it. | alerts |
