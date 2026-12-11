# service

The background service: keeps the store current from the event stream and
notifies when there is something worth cleaning. It wires `watching`,
`inventory`, `suggestions` and `alerts` and holds no rule of its own. It owns
no data. `attic daemon` runs it under launchd.

## Neighbours

```mermaid
flowchart LR
  service --> watching
  service --> inventory
  service --> suggestions
  service --> alerts
  service --> kernel
```

The binary builds it with the real event source, notifier and clock. Tests
build it with `ScriptedEvents`, `RecordingNotifier` and a fixed clock.

## States

```mermaid
stateDiagram-v2
  [*] --> Starting: new, reads the resume point
  Starting --> Scanning: ensure_scanned, no full scan yet
  Starting --> Reconciling: a full scan exists
  Scanning --> Reconciling
  Reconciling --> Stepping
  Stepping --> Stepping: step, Flow Continue
  Stepping --> Restarting: config changed the roots, Flow Restart
  Restarting --> [*]: attic daemon re-execs itself
```

Inside a step: take one batch, add it to the pending map (a lost history or a
config-folder change applies at once), apply what is due, then at most once a
minute recompute suggestions and decide on a notification, but only after it
applied something.
