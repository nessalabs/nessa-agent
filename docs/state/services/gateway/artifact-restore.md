---
id: gateway-artifact-restore
title: Repeat deletions after a restore
kind: statechart
status: proposed
parent: gateway
summary: A restore repeats the deletions a backup names in the order they were
  asked, so it ends with the artifacts there were.
sources:
  - design/features/gateway/artifact-store.md
diagramLinks: {}
model:
  spec: tla/services/gateway/ArtifactRestore.tla
  config: tla/services/gateway/ArtifactRestore.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-22T20:31:04.782Z
  config: tla/services/gateway/ArtifactRestore.cfg
  modelDigest: 9c21e1260dfbd3904ed6aa19734c60ff873817cfb87045b3228992a6379fedba
  states: 1286
  held:
    - SameAsBefore
  broke: []
  unchecked: []
---
# Repeat deletions after a restore

A backup carries the store and the chats. The store in it can be from before a
chat's deletion that the chats' part already names, so the first start after a
restore repeats every deletion it names.

```mermaid
stateDiagram-v2
    [*] --> Saved: the backup has the store and the deletions
    Saved --> Repeating: restored, first start
    Repeating --> Repeating: repeat the earliest deletion left
    Repeating --> Same: none left
    Same --> [*]
```

- Two chats have one artifact. Ann deletes the first and keeps its artifacts,
  then deletes the second with its artifacts, and the artifact goes. Repeated
  the other way round, the artifact would stay.
- A backup keeps when each deletion was asked and whether the artifacts were to
  go. Deletions of one moment are repeated by the chat's id.
- The model tells the store of each deletion as soon as it is asked. When one
  was held up and the store was told in the other order, a restore from an
  earlier backup ends in the order they were asked.
- All of it is one transaction. Repeating a deletion the store already has
  changes nothing.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `SameAsBefore` | After the last repeated deletion each chat has what it had, and an artifact is deleted exactly when it was before. |

The negative controls are in
[artifact-store.mjs](../../../../scripts/state-docs/probes/artifact-store.mjs).
