---
id: gateway-artifact-follow
title: A window follows one artifact
kind: statechart
status: implemented
parent: gateway
summary: A window that shows an artifact outside a chat is told of each change,
  also after a lost connection, and of nothing once it may not read it.
sources:
  - design/features/gateway/artifact-store.md
  - crates/nessa-gateway/src/product/subscription/artifacts.rs
  - src/desktop/workspace/adapters/gateway/artifact-changes.ts
diagramLinks: {}
sourceRevision: "b2e399869874421fac2df7f65518e4213615ed63"
model:
  spec: tla/services/gateway/ArtifactFollow.tla
  config: tla/services/gateway/ArtifactFollow.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-23T02:12:36.855Z
  config: tla/services/gateway/ArtifactFollow.cfg
  modelDigest: fb9acd8caf8ad8d3fada3de71e85d178c3d2ea53f64f1abcf70fbd41624bf560
  states: 1600
  held:
    - ShowsTheNewest
    - NothingToldAfterRevoke
    - NeverAhead
  broke: []
  unchecked: []
---
# A window follows one artifact

```mermaid
sequenceDiagram
    participant Window
    participant Gateway
    participant Store as Artifact store
    Window->>Gateway: Follow this artifact
    Gateway->>Store: Watch for changes, then read where it stands
    Gateway-->>Window: Followed, at change 4
    Note over Window: Shows change 3, so it reads again
    Store-->>Gateway: Something changed
    Gateway->>Gateway: May this person still read it?
    Gateway-->>Window: Renamed, change 5
    Note over Window: Connection lost, follows again
    Gateway-->>Window: Followed, at change 7
```

- The gateway watches before it reads, so a change in between is not missed.
- It asks who may read before each read, and tells only what that read found.
- The window reads again when it hears a change number above the one it shows,
  the number of the answer included.
- A lost connection loses what was on its way, a read included. Following again
  tells the newest number, and the window reads again if it shows less.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `ShowsTheNewest` | Once nothing is on its way, the window shows the newest change. |
| `NothingToldAfterRevoke` | Nothing that changed after access was taken away is told. |
| `NeverAhead` | No one shows or tells a change the store has not made. |

The negative controls are in
[artifact-follow.mjs](../../../../scripts/state-docs/probes/artifact-follow.mjs).
