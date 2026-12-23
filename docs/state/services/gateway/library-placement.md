---
id: gateway-library-placement
title: Two windows move one artifact
kind: statechart
status: implemented
parent: gateway
summary: Placements reach two windows late and in any order, and a request can
  be sent again. Both windows end on the place the store has.
sources:
  - design/features/gateway/library-folders.md
  - crates/nessa-artifacts/src/infrastructure/sql/folders.rs
  - src/desktop/library/model/library-folders.ts
sourceRevision: "3599a65277447a47339838eeefe627dcc38db041"
diagramLinks: {}
model:
  spec: tla/services/gateway/LibraryPlacement.tla
  config: tla/services/gateway/LibraryPlacement.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-22T21:22:25.919Z
  config: tla/services/gateway/LibraryPlacement.cfg
  modelDigest: 1a0bd02e8bd071115702dc74a4679a9c2fc39c6396cf1356a2896fa1db14b3dd
  states: 178
  held:
    - OncePerRequest
    - WindowsAgree
  broke: []
  unchecked: []
---
# Two windows move one artifact

```mermaid
sequenceDiagram
    participant One as Window 1
    participant Store
    participant Two as Window 2
    One->>Store: put it in folder a
    Two->>Store: put it at the top
    Store-->>One: at the top, change 3
    Store-->>One: in folder a, change 2 (late)
    Note over One: 2 is lower than 3, so it is not shown
    One->>Store: put it in folder a (the same request again)
    Store-->>One: in folder a, change 2 (its first answer)
```

- The store carries requests out one after the other, and counts each change.
- It keeps each request with its answer. The same request again changes nothing.
- A window shows a placement only when its change number is higher.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `OncePerRequest` | Each change was one request's, however often it was sent. |
| `WindowsAgree` | Windows that heard everything show the place the store has. |

The negative controls are in
[library-folders.mjs](../../../../scripts/state-docs/probes/library-folders.mjs).
