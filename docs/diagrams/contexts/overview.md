# Context map

One arrow means "uses the public entry of". No cycles. Defined by
[ADR-007](../../adr/ADR-007-domain-contexts.md), which is Proposed: this
shows the target until the code moves.

```mermaid
flowchart LR
  service --> watching
  service --> inventory
  service --> suggestions
  service --> alerts
  watching --> inventory
  suggestions --> inventory
  cleanup --> inventory
```

Foundation, drawn apart so the map stays readable: every context uses
`kernel` (`units`, `paths`, `error`, `config`). `kernel` uses none.

The binary crate (`launchd`, `commands`, the terminal app) is an edge. It uses
the entries of `service`, `inventory`, `suggestions`, `cleanup`, `alerts` and
`kernel`.
