---
id: gateway-attachments-publish-a-file-to-outputs
title: Publish a file to Outputs
kind: statechart
status: implemented
parent: gateway-attachments
summary: An agent's publish_file call keeps a file from its chat's folder and
  records it under the lease its turn runs under, one publish at a time, so
  Outputs shows the newest bytes of each name and nothing is kept unrecorded.
sources:
  - docs/state/tla/services/gateway/attachments/PublishFile.tla
  - crates/nessa-projection/src/projection.rs
  - crates/nessa-conversation/src/application/service/publish_file.rs
  - crates/nessa-conversation/src/infrastructure/folder_files.rs
  - crates/nessa-conversation/src/attachments.rs
  - crates/nessa-sdk/src/application/agent_execution/sessions/artifacts.rs
  - crates/nessa-conversation/src/application/publish_file.rs
  - crates/nessa-conversation/src/mcp_servers/conversation_tools.rs
sourceRevision: "ac540033fd607ce0a6f0c40a409357bf61ca6871"
diagramLinks: {}
model:
  spec: tla/services/gateway/attachments/PublishFile.tla
  config: tla/services/gateway/attachments/PublishFile.cfg
modelCheck:
  sourceRevision: "ac540033fd607ce0a6f0c40a409357bf61ca6871"
  checker: tlc-1.7.4
  date: 2026-12-13T08:35:12.091Z
  config: tla/services/gateway/attachments/PublishFile.cfg
  modelDigest: 9252a2194f91574d191a700b72299b805ad9e73604a7aae22b3079c6ebaee7a4
  states: 796
  held:
    - RecordedUnderItsLease
    - ShowsNewestRead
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
    Reading --> Refused: outside_folder / not_a_file / too_large / empty / not_found / changed
    Kept --> Recorded: same lease still latest and live, room left
    Kept --> TakenBack: lease ended or replaced / outputs_full
    Recorded --> [*]: answer held or alreadyHeld
    Recorded --> [*]: record kept but its save failed / answer not_saved
    TakenBack --> [*]: answer lease_ended / outputs_full
    Refused --> [*]
```

The call keeps the lease its turn runs under from admission. The record is
asked under the conversation's own lock and names that lease; if the lease
ended, or another lease replaced it, the record is refused and the bytes are
taken back. The lease id is the version that drops a stale answer. A call
whose turn ended while the same lease stays live is still recorded, for the
person of the turn it was admitted in.

A record the session keeps but could not save answers `not_saved`: the
bytes stay held for it and Outputs shows it, but the agent is told it may
not outlast a restart.

The file is opened through the chat's folder one name at a time, never
following a link, so a folder swapped for a link after the check refuses the
call rather than reading outside the folder.

A conversation publishes one file at a time, from reading the file to
answering. Two calls for the same name therefore record in the order they
read. Outputs shows the newest record of each name, and the newest record
per name is chosen before the view keeps its newest 64 names.

The same bytes published again are recorded once only while they are
already the newest record of their name:
[Publish the same file again](publish-the-same-file-again.md).

A name whose newest version is markdown or HTML is a document: another
publish of it must name the artifact, its newest version as the base, and
`replace`, or it is refused `replace_required` (`stale_version` for an older
base). Those rules are
[Writes to a document or page](../artifact-edits.md).

What happens to the bytes (shared holds, refusals, deletes, cancelled calls)
is [What publishing a file keeps](publish-a-file-keeps-its-bytes.md).

## Rules the model checks

[`PublishFile.tla`](../../../tla/services/gateway/attachments/PublishFile.tla)
models two calls for one name, an edit to the file, and the lease ending and
a new one starting at any time.

| Rule | Meaning |
|---|---|
| `RecordedUnderItsLease` | Every record names the lease its call was admitted under, and that lease was the latest and live when it was recorded. |
| `ShowsNewestRead` | Outputs never shows an older read that finished recording later. |

| Control | Breaks |
|---|---|
| Record when any lease is live, not the call's own | `RecordedUnderItsLease` |
| Let two calls read and record at once | `ShowsNewestRead` |

The controls are in
[`scripts/state-docs/probes/publish-file.mjs`](../../../../../scripts/state-docs/probes/publish-file.mjs).
Path containment (inside the folder, symlinks resolved, no escaping link),
the size bound, the media type and the per-name view are pure checks and are
unit-tested. The media type has one owner: `media_type_for`, read from the
extension of the path as the call gave it (a link keeps the link's own
name). The agent cannot declare one and the
artifact's name never decides it, so the chip, Outputs and the Library all
show the kind the file is.

## Model coverage

Disposition: direct model, proposed.
