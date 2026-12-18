# ADR-011: Local Time Machine snapshots

**Status:** Accepted, built 2026-12-18. Extends the probes of
[ADR-003](ADR-003-suggestion-selection.md); [ADR-007](ADR-007-domain-contexts.md)
and [ADR-010](ADR-010-permanent-delete.md) are unchanged.

## Context

attic says "Could free 54 GB", and after a clean the disk may still look
full. One cause is the Trash, which the footer already explains. The other is
APFS local snapshots: when Time Machine or macOS keeps a local snapshot, the
blocks of a deleted file stay on disk until the snapshot is thinned, which
macOS does by itself when space runs short, or after about a day. So the
number is right about what attic's files hold and can be wrong about what
the person gets back.

attic cannot fix that, and it must not try. Thinning a snapshot deletes a
backup point. It can say that snapshots exist, how many, and how old the
oldest is, so the number is not read as a promise.

## Decision

**Tell, never thin.** A new probe question, `Probe::local_snapshots()`,
answers with a count and the oldest snapshot's time, or nothing. The notice
appears wherever "Could free" does, as one line:

> 3 local Time Machine snapshots, the oldest 2 days old. Deleted space may
> not come back until macOS thins them.

- **TUI:** in the footer note, next to the Trash note, only when the count
  is above zero. It wraps like the rest of the footer.
- **`attic suggest`:** a line after "Could free", and a `local_snapshots`
  object in `--json` (`count`, `oldest_days`), absent when there are none.
  JSON fields stay unstable until 1.0.
- **`attic status`:** not changed. It has no suggestion total to qualify.

**Where it runs.** `SystemProbe` runs `tmutil listlocalsnapshotdates /` and
parses the dates. The service never asks (`NoProbe` answers nothing). The
app asks after its first frame, through the same `CachedProbe` (5 minutes) as
the other probes. `suggest` asks once. The call has a 3 second limit: a
`tmutil` that hangs is the same as no answer, and attic draws without the
notice. Any failure, a missing binary, a non-zero exit or output that does not
parse, also means no notice. A missing notice is the old behavior, never a
broken screen.

**No size.** `tmutil` and `diskutil apfs listSnapshots` report names and
dates, not how much space a snapshot pins; APFS does not compute that
cheaply. The notice does not guess a number.

**Only the volume holding home matters, and `/` is asked.** Local snapshots
belong to the data volume, and `tmutil` accepts `/` for it. The first
version asks for `/` and does not follow a home folder on another volume;
the scan roots are the home folder in practice.

```mermaid
sequenceDiagram
  participant U as User
  participant T as TUI
  participant C as CachedProbe
  participant S as SystemProbe
  participant M as tmutil
  U->>T: opens attic
  T->>U: first frame, no probes
  T->>C: local_snapshots()
  alt cached within 5 minutes
    C-->>T: the last answer
  else
    C->>S: local_snapshots()
    S->>M: listlocalsnapshotdates / (3 s limit)
    M-->>S: dates, or nothing, or no answer
    S-->>C: count and oldest, or None
    C-->>T: the same
  end
  T->>U: footer notice when the count is above zero
```

```mermaid
stateDiagram-v2
  [*] --> Unknown: before the first probe
  Unknown --> None: no snapshots, tmutil missing, failed, timed out or unparsable
  Unknown --> Some: one or more dates parsed
  None --> Some: asked again after 5 minutes
  Some --> None: asked again after 5 minutes
  None --> [*]
  Some --> [*]
```

## Diagrams

- [suggestions](../diagrams/contexts/suggestions.md): the new probe question.
- [Context map](../diagrams/contexts/overview.md): unchanged, the probe lives
  in `suggestions`.

## Domain documents

- [Glossary](../glossary.md): local snapshot.
- `crates/attic-core/src/suggestions/probe.rs` and `system_probe.rs`.
- README, "What it suggests" and `attic suggest`.

## Consequences

- The headline number is no longer read as a promise on a Mac that holds
  snapshots. A Mac without them sees no change at all.
- A new program is run by the app, after the first frame and at most every
  5 minutes: `tmutil`, read only. It adds one process spawn to a probe pass
  that already spawns `mdls` and `git`.
- The parser rests on `tmutil`'s documented output (a header line, then one
  `YYYY-MM-DD-HHMMSS` date per line, in local time). It was written without
  a Mac that holds snapshots: the spike machine had none and no Time Machine
  destination, so only the empty output (the header and nothing else) was
  seen. A different format reads as "none", so the notice is lost, never wrong.
  The owner's first real run on a Mac with snapshots is the check.
- The oldest age is shown in whole days, from the local time in the name, so
  a change of time zone can move it by a day.

## Alternatives considered

- **Offer `tmutil thinlocalsnapshots`.** Rejected: it deletes backup points
  behind a person's back, and the macOS rule for thinning is better informed
  than anything attic knows. The notice points at it in words only when the
  person asks (README).
- **Show a size.** Rejected: no cheap source. A wrong number is worse than
  none.
- **Ask from the service.** Rejected: the service only needs sizes, and the
  notice is for a screen someone is looking at.
- **A separate `SnapshotProbe` seam.** Rejected: it would repeat the cache
  and the double. The probe already is the place for slow outside facts
  about the disk, and `FakeProbe` and `NoProbe` need one more field and one
  more method.

## Open questions

None for the owner. The one check left is on real hardware, see the
consequences.
