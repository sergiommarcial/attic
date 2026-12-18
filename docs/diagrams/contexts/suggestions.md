# suggestions

What could be cleaned: which folders and files are worth suggesting, how they
rank, and the checks run on the ones picked. It owns no data. It reads
candidates from `inventory` and runs `mdls` and `git` only after picking.

## Neighbours

```mermaid
flowchart LR
  suggestions --> inventory
  suggestions --> kernel
  service --> suggestions
```

The binary uses it for the app's list and for the protected-path refusal.

## States

One candidate on its way through `suggest`.

```mermaid
stateDiagram-v2
  [*] --> Candidate: size at or above the minimum
  Candidate --> Dropped: unreadable, or a protected path
  Candidate --> Deferred: largest child holds 80 percent
  Candidate --> Skipped: used within 7 days and holds other candidates
  Candidate --> Picked: ranked by size and idle days, at most 20
  Picked --> Nested: inside a picked item
  Picked --> Assessed: probe adds warnings, newer of Spotlight and newest change wins, a table adds the label of a well-known folder (ADR-012)
  Dropped --> [*]
  Deferred --> [*]
  Skipped --> [*]
```

The service uses `NoProbe`. The app draws a first frame without probes, then
asks a `CachedProbe` (5 minutes).

The probe also answers one question about the whole disk rather than a pick:
`local_snapshots` ([ADR-011](../../adr/ADR-011-local-snapshot-notice.md)). It
runs `tmutil listlocalsnapshotdates /` with a 3 second limit and says how many
snapshots exist and when the oldest was taken, or nothing. The app shows it in
the footer and `attic suggest` after "Could free". The sequence and states are
in the ADR.
