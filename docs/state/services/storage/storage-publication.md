---
id: storage-publication
title: Private publication and acknowledgement
kind: operation
status: implemented
summary: "Publishing here means putting a prepared private file at its intended
  location."
parent: storage
sourceRevision: "347143c67154ee8d9bc094554bb19b5df71a66a1"
sources:
  - crates/nessa-local-storage/src/retained_directory.rs
diagramLinks: {}
model:
  spec: tla/services/storage/Publication.tla
  config: tla/services/storage/Publication.cfg
modelCheck:
  sourceRevision: "347143c67154ee8d9bc094554bb19b5df71a66a1"
  checker: tlc-1.7.4
  date: 2026-11-29T11:17:42.175Z
  config: tla/services/storage/Publication.cfg
  modelDigest: 96b85adc702f02cdb90dd74bf53127b8ed060538a77406b35bd9e874689960bc
  states: 9
  held:
    - TypeOK
    - RenameDisarmsReservation
    - NoNewerRemoval
    - AcknowledgementDoesNotErase
  broke: []
  unchecked: []
---
# Private publication and acknowledgement

Publishing here means putting a prepared private file at its intended location. Nessa first prepares and syncs the file, then renames it and confirms the containing directory was synced. Replacement is explicit: callers such as the install receipt writer can require an exclusive rename, which refuses an occupied destination.

The new file can already be visible when a later sync fails. Error therefore does not mean nothing changed. Cleanup has its own result and must not remove a newer publication. Platform limits remain part of the storage contract.

If the reserved file cannot be reopened, storage attempts cleanup using the same retained authority. The error retains the reopen cause and, if cleanup also fails, its distinct cause. A caller can report both without logging a path. Either cause can establish unsafe storage, but the replacement-only classification requires no independent cleanup failure.

```mermaid
stateDiagram-v2
    [*] --> Reserved: reserve_temp / retain origin authority
    [*] --> Refused: reservation reopen fails / retain any cleanup failure
    Reserved --> Published: publish_new or replace [binding and identity match] / flush and rename
    Reserved --> Refused: validation or rename fails / attempt origin-only cleanup
    Reserved --> Discarded: discard / remove matching reservation
    Published --> Acknowledged: flush and binding checks pass / sync directory
    Published --> Unacknowledged: acknowledgement fails / retain published identity and handle
```

## Further reading

[Source](../../../../crates/nessa-local-storage/src/retained_directory.rs)

## Model coverage

Direct model: One origin-bound reservation, rename before directory acknowledgement, retained published identity on failure and newer destination replacement. For the installer's exclusive publication and receipt ordering, see [Move Nessa to Applications](../host/startup/move-to-applications.md).

The finite model checks safety only. OS inode/handle binding checks and permissions are trusted boundaries; multi-process adversaries, platform durability and every caller cleanup policy are not proven. Terminal states may stutter; no eventual completion or implementation proof is claimed.

The checkpoint covers the retained-directory publication and acknowledgement owner. Reading regression sources is not a test run.
