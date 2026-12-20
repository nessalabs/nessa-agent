---
id: enterprise-visitor-windows
title: "Keep per-window visitor sessions independent while using the newest groups"
kind: statechart
status: proposed
parent: enterprise
summary: "A person may open multiple visitor windows to the same sibling
  organization. Opening a second window never ends the first, older statements
  are refused while a newer statement is still within its life, and every call
  uses the groups of the newest accepted statement for the person."
sources:
  - docs/state/tla/services/enterprise/VisitorWindows.tla
  - docs/design/enterprise-layer/contracts.md
diagramLinks: {}
model:
  spec: tla/services/enterprise/VisitorWindows.tla
  config: tla/services/enterprise/VisitorWindows.cfg
  steps:
    RegistryMoves: "The home organization's registry revision advances."
    Sign: "The home organization signs a visitor statement at the current registry
      revision."
    ForgetEarly: "A statement reaches the end of its lifetime and leaves the kept set."
    Restart: "The target gateway restarts and enters warm-up before admitting visitors."
    Warm: "The target gateway finishes warm-up and begins admitting visitors."
    Admit: "A window presents a statement and opens a visitor session if not older
      than the person's newest kept statement."
    Close: "A window closes without disturbing other open windows."
    Call: "A call on a live window reads the groups of the person's newest accepted
      statement."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-20T00:52:06.641Z
  config: tla/services/enterprise/VisitorWindows.cfg
  modelDigest: 0150895650f942c02acedd3bfbfa294742b093dd4f67dd13cdc0f0cd2e530e56
  states: 481
  held:
    - TypeOK
    - NewestSurvivesEnd
    - NewestGroupsOnly
    - DropsOlder
    - WindowsIndependent
    - Witness
  broke: []
  unchecked: []
---
# Keep per-window visitor sessions independent while using the newest groups

Each browser or desktop window establishes its own visitor connection, while
the target gateway tracks the newest accepted statement per person across all
open windows.

## Who owns what

- **Home organization**: signs statements stamped with its registry revision.
- **Target gateway roster**: tracks each window's session independently and
  retains the person's newest accepted statement for the statement's lifetime.

## State flow

```mermaid
stateDiagram-v2
    [*] --> None
    None --> Live: Admit(w, st) after warm-up when st >= newest
    Live --> Live: Call(w) using newest statement's groups
    Live --> Ended: Close(w) (other windows stay live)
```
