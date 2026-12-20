---
id: enterprise-visitor-age-timer
title: "End visitor sessions in time when the view ages or the statement expires"
kind: statechart
status: proposed
parent: enterprise
summary: "A single deadline timer wakes the visitor sweep at the earliest of the
  held view's maximum age and any live session's statement expiry. After each
  sweep, the timer rearms from the current state so no visitor session survives
  past its deadline."
sources:
  - docs/state/tla/services/enterprise/VisitorAgeTimer.tla
  - docs/design/enterprise-layer/contracts.md
diagramLinks: {}
model:
  spec: tla/services/enterprise/VisitorAgeTimer.tla
  config: tla/services/enterprise/VisitorAgeTimer.cfg
  steps:
    Age: "Time advances toward the held view's maximum age."
    Expire: "A live visitor statement reaches its expiry time."
    ApplyView: "A fresh enterprise view arrives and updates the view-age deadline."
    Fire: "The deadline timer fires and wakes the sweep."
    SweepRead: "The sweep inspects the current view age and statement expiry."
    SweepEnd: "The sweep ends expired sessions and rearms the timer from the read state."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-20T00:52:18.495Z
  config: tla/services/enterprise/VisitorAgeTimer.cfg
  modelDigest: c3995d0b8bde8653ceb1b7331426c8ed046b687eede7fafa395e92557ec91a5b
  states: 107
  held:
    - TypeOK
    - NoSessionPastDeadline
    - Witness
    - EndsInTime
  broke: []
  unchecked: []
---
# End visitor sessions in time when the view ages or the statement expires

This page models the liveness and safety of the visitor deadline timer so no
session remains live past the held view's max age or its own statement expiry.

## Who owns what

- **Visitor deadline timer**: armed from the earliest active deadline and
  rearmed after every sweep from the state read under lock.

## State flow

```mermaid
stateDiagram-v2
    [*] --> Armed
    Armed --> Fired: Fire at view max age or statement expiry
    Fired --> Swept: SweepRead -> SweepEnd
    Swept --> Armed: Rearm from remaining live deadlines
```
