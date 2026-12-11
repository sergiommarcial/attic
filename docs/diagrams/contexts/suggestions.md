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
  Picked --> Assessed: probe adds warnings, newer of Spotlight and newest change wins
  Dropped --> [*]
  Deferred --> [*]
  Skipped --> [*]
```

The service uses `NoProbe`. The app draws a first frame without probes, then
asks a `CachedProbe` (5 minutes).
