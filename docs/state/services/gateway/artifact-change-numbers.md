---
id: gateway-artifact-change-numbers
title: An artifact's change number
kind: statechart
status: proposed
parent: gateway
summary: Every change of an artifact, a version, a comment write or its removal,
  gets a number higher than every change before it, its newest version plus its
  comment change count, read under the conversation's session lock.
sources:
  - design/features/desktop/chat-artifacts.md
  - protocol/product/v1.json
diagramLinks: {}
model:
  spec: tla/services/gateway/ArtifactChangeNumbers.tla
  config: tla/services/gateway/ArtifactChangeNumbers.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-10T07:22:35.963Z
  config: tla/services/gateway/ArtifactChangeNumbers.cfg
  modelDigest: 9a9f84522568a8285bdb6550290de634f5e3da12461a9e6f87c07b32270bee39
  states: 279
  held:
    - ChangeNumberIncreases
  broke: []
  unchecked: []
---
# An artifact's change number

A window applies an artifact read (a list page, a versions answer) or an
`artifact.changed` event only when its `change` is higher than the one it
shows (a write's answer only acknowledges the write), so every change of one
artifact must get a number higher than every change before it. Versions are
the session's and comments are the comment store's, so one number is only
ordered if both are read in one step.

The number is `v + c`: `v` is the artifact's newest version, `c` the comment
store's count of its comment changes (thread, reply, resolve), kept in the
artifact's row after its comments are removed. Removing the artifact gets
`v + c + 1`, final for every view.

Versions are recorded, and the artifact removed, while holding the
conversation's session lock. A comment write reads the session without the
lock to pick what it names, then, holding the session lock, reads whether
the artifact is still listed and its newest version and runs the comment
store's transaction. The lock order is always the session lock, then the
comment store, never the other way; the lock is held for the store
transaction only, never across agent or network work. A comment read of an
open chat takes the same scope, so its `v` and `c` are one snapshot. A chat
that is not open has no writer: its read takes `v` from the committed
records and `c` from the store, and reads under the lock instead when the
chat opened meanwhile.

`c` lives in the comment store. A store that is lost or reset starts `c`
again at 0, so numbers after that can be lower than ones a window already
shows; the window shows the older state until the next higher number.

```mermaid
stateDiagram-v2
    [*] --> Listed: version 1, change 1
    Listed --> Listed: version recorded / v + 1 + c
    Listed --> Listed: comment write under the session lock / v + c + 1
    Listed --> Removed: unpublish / v + c + 1, final
    Removed --> Removed: a late comment write / comment_target_gone, no number
```

Built by phase B: comment answers carry `v + c`. Numbering a recorded
version and a removal, and the `artifact.changed` events that carry them,
are phase A's. Phase A's build has no comment writes, so it numbers with
`c = 0`; each of its behaviours is a behaviour of the model with no writes,
so the rule holds there too.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `ChangeNumberIncreases` | Every change gets a number higher than every change before it. |

The negative controls are in
[artifact-comments.mjs](../../../../scripts/state-docs/probes/artifact-comments.mjs).
