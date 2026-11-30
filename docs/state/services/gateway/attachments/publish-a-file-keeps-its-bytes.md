---
id: gateway-attachments-publish-a-file-keeps-its-bytes
title: What publishing a file keeps
kind: statechart
status: implemented
parent: gateway-attachments
summary: A publish_file call keeps bytes only while a record names them, lets go
  of only what it claimed, and always gives back the conversation's publish
  slot.
sources:
  - docs/state/tla/services/gateway/attachments/PublishHold.tla
  - crates/nessa-attachments/src/application/service.rs
  - crates/nessa-conversation/src/application/service/publish_file.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/attachments/PublishHold.tla
  config: tla/services/gateway/attachments/PublishHold.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-11-30T10:14:39.622Z
  config: tla/services/gateway/attachments/PublishHold.cfg
  modelDigest: 36c2330c3d594a6a4111e646733a74aaa36198b5b978c1cc79644b094d02f6a8
  states: 322
  held:
    - HeldOnlyIfRecorded
    - RecordedIsHeld
    - SlotFreed
    - NothingAfterDelete
  broke: []
  unchecked: []
---
# What publishing a file keeps

The bytes side of [Publish a file to Outputs](publish-a-file-to-outputs.md).
The conversation keeps each file once, by its bytes. A publish of bytes the
conversation already keeps shares that hold and claims nothing; a publish of
new bytes holds them under its own claim until the conversation records them.

```mermaid
stateDiagram-v2
    [*] --> Waiting
    Waiting --> Reading: the publish slot is free
    Reading --> Claimed: new bytes, held under this call's claim
    Reading --> Shared: bytes already held, nothing claimed
    Claimed --> Recorded: record accepted
    Shared --> Recorded: record accepted
    Claimed --> TakenBack: record refused or call abandoned
    Shared --> [*]: record refused or call abandoned, nothing to give back
    Recorded --> [*]
    TakenBack --> [*]
```

The slot is held from the read to the answer and is given back on every
exit, a cancelled or timed-out call included. That is what lets a refusal
take back its own claim without ever taking a hold another call is about to
share. A file that changes while it is read fails its size or digest check
and is refused with nothing held.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `HeldOnlyIfRecorded` | Bytes stay held only while recorded or while a call is still on its way to recording them. |
| `RecordedIsHeld` | Everything recorded is still held. |
| `SlotFreed` | The slot is only ever taken by a call that has not answered yet. |
| `NothingAfterDelete` | After the conversation is deleted, nothing is held or recorded. |

| Control | Breaks |
|---|---|
| Take back bytes the call shared, not claimed | `RecordedIsHeld` |
| Keep the bytes when the record is refused | `HeldOnlyIfRecorded` |
| Keep the slot when a call is abandoned | `SlotFreed` |
| Hold new bytes after a delete | `NothingAfterDelete` |

The controls are in
[`scripts/state-docs/probes/publish-file.mjs`](../../../../../scripts/state-docs/probes/publish-file.mjs).

## Model coverage

Disposition: direct model, proposed.
