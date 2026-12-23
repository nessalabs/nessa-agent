---
id: gateway-follow-live
title: Facts that have no place
kind: statechart
status: proposed
parent: gateway
summary: Which chats run, or what another gateway shares, moves no stored
  change. A follow tells such facts whole on every open.
sources:
  - design/features/gateway/following.md
  - crates/nessa-gateway/src/product/subscription/list_feed.rs
  - crates/nessa-gateway/src/product/subscription/target.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/FollowLive.tla
  config: tla/services/gateway/FollowLive.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-23T08:32:00.994Z
  config: tla/services/gateway/FollowLive.cfg
  modelDigest: efb161d4f0d0b585860e9eb14f05a1325565953d5968fc02d86327955a3a5d2b
  states: 125
  held:
    - NeverAhead
    - NeverStuck
    - Arrives
  broke: []
  unchecked: []
---
# Facts that have no place

Some facts a follow tells are not stored changes. A chat's row says whether it runs,
and a list also has chats that another gateway shares. This page follows one such
fact. It is a design.

```mermaid
stateDiagram-v2
    [*] --> Untold: open
    Untold --> Told: tell the fact whole
    Told --> Untold: the fact changed
    Told --> Untold: a fresh start was sent
    Told --> Closed: cut
    Untold --> Closed: cut
    Closed --> Untold: open again
```

A place cannot say what the caller knows of such a fact. So after a cut, a chat that
stopped meanwhile would be shown as running for good. A fresh start in the middle of an
open follow also makes the caller drop such facts. The rule is: everything a follow
tells either has a place or is told whole on every open and in every fresh start.

For the chat list this is one change with every running chat and every shared row. A
row that is not in it does not run, or is no longer shared. It comes after the stored
rows and before the start or the catching up counts as complete.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `NeverAhead` | The caller is never told a fact before it is so. |
| `NeverStuck` | With nothing left to tell, the caller shows the fact as it is. |
| `Arrives` | Once changes and cuts stop, the caller shows the fact as it is. |

Checked with three values and two cuts or fresh starts.

The controls are in
[follow.mjs](../../../../scripts/state-docs/probes/follow.mjs).
