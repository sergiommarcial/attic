# Context map

One arrow means "uses the public entry of". No cycles. Defined by
[ADR-007](../../adr/ADR-007-domain-contexts.md). The arrows are the allowed
map in `crates/attic-core/tests/architecture.rs`, which also fails on an
import the map doesn't allow.

```mermaid
flowchart LR
  service --> watching
  service --> inventory
  service --> suggestions
  service --> alerts
  watching --> inventory
  suggestions --> inventory
  cleanup --> inventory
  cleanup --> suggestions
```

Foundation, drawn apart so the map stays readable: every context uses
`kernel` (`units`, `paths`, `error`, `config`). `kernel` uses none.

The binary crate (`launchd`, `commands`, the terminal app) is an edge. It uses
the entries of `service`, `inventory`, `suggestions`, `cleanup`, `alerts` and
`kernel`.
