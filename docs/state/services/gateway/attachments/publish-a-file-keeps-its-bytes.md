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
  date: 2026-12-03T22:25:56.181Z
  config: tla/services/gateway/attachments/PublishHold.cfg
  modelDigest: f968cbd338ff295cbc3a0df1d038496234ab79e0eee2b3ec970b5494423b4ee1
  states: 285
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

A close waits for the same slot:

```mermaid
stateDiagram-v2
    [*] --> Read: slot free, taken, records' files read through the head first seen
    Read --> [*]: every other hold let go, slot given back
    Read --> [*]: abandoned, nothing let go, slot given back
```

The slot is held from the read to the answer and is given back on every
exit, a cancelled or timed-out call included. That is what lets a refusal
take back its own claim without ever taking a hold another call is about to
share. A file that changes while it is read fails its size or digest check
and is refused with nothing held.

Closing the conversation is not an unpublish. A close lets go of the holds
on uploads nothing lists any more, and keeps the hold on every file the
conversation's records still list, so Outputs never shows a file whose bytes
are gone. Only a delete or an unpublish of that record lets its bytes go.

The close takes the same publish slot, from reading which files the records
list until it has let go, so no publish can record a file or claim bytes in
between. Other commands may still add records while it reads, so its read
can come back stale. That is enough: only a publish records a file, so the
read only has to reach the end of the history as it stood once the close had
the slot, which the first read's head is at or past. The close reads on
until it gets there. A close whose reads stop getting further, or cannot see
the head at all, lets go of nothing and says so.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `HeldOnlyIfRecorded` | Bytes stay held only while recorded or while a call is still on its way to recording them. |
| `RecordedIsHeld` | Everything recorded is still held. |
| `SlotFreed` | The slot is only ever taken by a call that has not answered yet, or a close that has not let go yet. |
| `NothingAfterDelete` | After the conversation is deleted, nothing is held or recorded. |

| Control | Breaks |
|---|---|
| Take back bytes the call shared, not claimed | `RecordedIsHeld` |
| Keep the bytes when the record is refused | `HeldOnlyIfRecorded` |
| Keep the slot when a call is abandoned | `SlotFreed` |
| Hold new bytes after a delete | `NothingAfterDelete` |
| Let go of every hold when the conversation closes | `RecordedIsHeld` |
| Close reads and lets go without keeping the publish slot | `RecordedIsHeld` |
| Close lists the files from a read that stops short of the end | `RecordedIsHeld` |

The controls are in
[`scripts/state-docs/probes/publish-file.mjs`](../../../../../scripts/state-docs/probes/publish-file.mjs).

## Model coverage

Disposition: direct model, proposed.
