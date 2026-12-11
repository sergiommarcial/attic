# alerts

Telling the user there is something to clean: when a notification is due, what
it says, and how it is shown (`osascript`). It owns no data. The baseline it
works from is read and written by `service` through `inventory`, and passed in
as arguments, so the policy has no storage code.

## Neighbours

```mermaid
flowchart LR
  alerts --> kernel
  service --> alerts
```

## States

The notification state kept by the baseline.

```mermaid
stateDiagram-v2
  [*] --> Below: no notification yet
  Below --> Sent: total reaches the threshold, and the daily cap allows it
  Sent --> Sent: total grew by the threshold since the last one, and the cap allows it
  Sent --> Lowered: a cleanup brought the total under the baseline
  Lowered --> Sent: total grew by the threshold over the lowered baseline
```

The click does nothing: that needs a signed app bundle.
