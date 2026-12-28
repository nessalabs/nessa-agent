---
id: gateway-library-folders
title: Folders in the Library
kind: statechart
status: implemented
parent: gateway
summary: Folders and artifacts are moved and folders deleted from several
  windows. No folder ends inside itself, and nothing is left in a folder that is
  gone.
sources:
  - design/features/gateway/library-folders.md
  - crates/nessa-artifacts-core/src/folders.rs
  - crates/nessa-artifacts/src/infrastructure/sql/folders.rs
  - crates/nessa-artifacts/src/infrastructure/memory/folders.rs
sourceRevision: "3599a65277447a47339838eeefe627dcc38db041"
diagramLinks: {}
model:
  spec: tla/services/gateway/LibraryFolders.tla
  config: tla/services/gateway/LibraryFolders.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-22T21:22:06.956Z
  config: tla/services/gateway/LibraryFolders.cfg
  modelDigest: fed19b93588b773298141f2f981b385e8a3a1913ded183d2d1616c457f14711b
  states: 890
  held:
    - NoLoop
    - NothingLost
  broke: []
  unchecked: []
---
# Folders in the Library

A folder can be in another folder. Two windows can each ask for a move that is
fine alone and closes a loop together: `a` into `b`, and `b` into `a`. The store
takes one after the other and decides each on what is there then.

```mermaid
stateDiagram-v2
    state "At the top" as Top
    state "In another folder" as Inside
    [*] --> Top: made
    Top --> Inside: moved, and the other one is not inside it
    Inside --> Top: moved out, or the other one was deleted
    Inside --> Inside: moved, or the other one was deleted inside a third
    Top --> Top: a move into itself or what it holds is refused
    Top --> [*]: deleted
    Inside --> [*]: deleted
```

- Deleting a folder puts what it held where the folder was, in one transaction.
- A move into a folder that was deleted meanwhile is refused.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `NoLoop` | No folder is inside itself, directly or through the other one. |
| `NothingLost` | Folders and the artifact are in a place that is there. |

The model has two folders. The proofs in `crates/nessa-artifacts-core` cover how
the way up is read, over every arrangement of four. The negative controls are in
[library-folders.mjs](../../../../scripts/state-docs/probes/library-folders.mjs).
