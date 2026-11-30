---
id: gateway-attachments-publish-a-file-to-outputs
title: Publish a file to Outputs
kind: statechart
status: proposed
parent: gateway-attachments
summary: An agent's publish_file call keeps a file from its chat's folder and
  records it under the lease its turn runs under, one publish at a time, so
  Outputs shows the newest bytes of each name and nothing is kept unrecorded.
sources:
  - docs/state/tla/services/gateway/attachments/PublishFile.tla
  - crates/nessa-conversation/src/application/service/publish_file.rs
  - crates/nessa-conversation/src/infrastructure/folder_files.rs
  - crates/nessa-conversation/src/attachments.rs
  - crates/nessa-sdk/src/application/agent_execution/sessions/artifacts.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/attachments/PublishFile.tla
  config: tla/services/gateway/attachments/PublishFile.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-11-30T10:09:31.109Z
  config: tla/services/gateway/attachments/PublishFile.cfg
  modelDigest: 531017f0c27a12ec598f7e3533be90afa51b0dcdf11b13aa6892a0de38ae9ac2
  states: 796
  held:
    - RecordedUnderItsLease
    - HeldOnlyIfRecorded
    - ShowsNewestRead
    - OneEntryPerName
  broke: []
  unchecked: []
---
# Publish a file to Outputs

An agent shows the person a file it made by calling `publish_file` on the
`nessa-agents` server with a path in its chat's folder and, if it likes, a
name. The file then appears in the chat's Outputs.
[#1576](https://github.com/nessalabs/nessa-agent/issues/1576) builds it.

## One call

```mermaid
stateDiagram-v2
    [*] --> Admitted: turn running under a live lease, Cedar allows publish_file
    [*] --> Refused: no turn / not allowed
    Admitted --> Waiting: the chat's folder is found
    Admitted --> Refused: no folder / elsewhere
    Waiting --> Reading: the conversation's publish slot is free
    Reading --> Kept: inside the folder, a regular file, 1 byte to 64 MiB
    Reading --> Refused: outside_folder / not_a_file / too_large / empty / not_found
    Kept --> Recorded: same lease still latest and live
    Kept --> TakenBack: lease ended or replaced / no room
    Recorded --> [*]: answer held or alreadyHeld
    TakenBack --> [*]: answer lease_ended / outputs_full
    Refused --> [*]
```

The call keeps the lease its turn runs under from admission. The record is
asked under the conversation's own lock and names that lease; if the lease
ended, or another lease replaced it, the record is refused and the bytes are
taken back. The lease id is the version that drops a stale answer.

A conversation publishes one file at a time, from reading the file to
recording it. Two calls for the same name therefore record in the order they
read, and Outputs, which shows the newest record of each name, always shows
the newest bytes that were read.

## Rules the model checks

[`PublishFile.tla`](../../../tla/services/gateway/attachments/PublishFile.tla)
models two calls for one name, edits to the file at any time, and the lease
ending and a new one starting at any time.

| Rule | Meaning |
|---|---|
| `RecordedUnderItsLease` | Every record names the lease its call was admitted under, and that lease was the latest and live when it was recorded. |
| `HeldOnlyIfRecorded` | A finished call keeps bytes only when the conversation recorded them. |
| `ShowsNewestRead` | Outputs shows the bytes of the newest recorded read, never an older read that finished later. |
| `OneEntryPerName` | Outputs shows one entry for a name. |

| Control | Breaks |
|---|---|
| Record when any lease is live, not the call's own | `RecordedUnderItsLease` |
| Keep the bytes when the record is refused | `HeldOnlyIfRecorded` |
| Let two calls read and record at once | `ShowsNewestRead` |

The controls are in
[`scripts/state-docs/probes/publish-file.mjs`](../../../../../scripts/state-docs/probes/publish-file.mjs).
Path containment (inside the folder, symlinks resolved, no escaping link),
the size bound and the media type are pure checks of one read and are
unit-tested against real folders.

## Model coverage

Disposition: direct model, proposed.
