---
id: gateway-output-unpublish
title: Delete an artifact a chat published
kind: statechart
status: implemented
parent: gateway
summary: The owner's artifact.unpublish names one artifact by id, removes every
  version of it and nothing of another artifact, owes the removal of its
  comments, and lets go of the held bytes under the chat's session lock unless a
  message the person sent or a remaining record still shows the same bytes.
sources:
  - crates/nessa-conversation/src/application/service/unpublish.rs
  - crates/nessa-sdk/src/application/agent_execution/sessions/manager.rs
  - crates/nessa-sdk/src/application/agent_execution/sessions/artifacts.rs
  - crates/nessa-attachments/src/application/service.rs
  - crates/nessa-gateway/src/product/conversation.rs
  - src/desktop/workspace/adapters/gateway/outputs-gateway.ts
diagramLinks: {}
model:
  spec: tla/services/gateway/OutputUnpublish.tla
  config: tla/services/gateway/OutputUnpublish.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-10T06:18:03.920Z
  config: tla/services/gateway/OutputUnpublish.cfg
  modelDigest: de62f28cb7cf2d1f4dc618a49a32e882124559e98ff8f5c7f8cbb328ecdbb648
  states: 1496
  held:
    - TypeOK
    - RecordedIsHeld
    - NamedIsHeld
    - NoHoldForgotten
    - OnlyItsArtifact
    - GoneNeverListed
    - CommentsFollowArtifact
    - UnpublishLeavesNothing
  broke: []
  unchecked: []
---
# Delete an artifact a chat published

Delete in the Outputs view's ⋯ menu asks the gateway for
`artifact.unpublish { conversationId, requestId, artifactId }`. Only the
chat's owner may (manifest grant `conversation.write`, Cedar action
`artifact.unpublish`, no rule for shares or paired readers). An artifact is
a published name in a chat, with the id its first record minted and dense
versions after it ([Artifact versions](artifact-versions.md)).

```mermaid
stateDiagram-v2
    [*] --> Listed
    Listed --> Removing: artifact.unpublish / session lock taken
    Removing --> Releasing: ArtifactRemoved saved, every version of this artifact gone, its comments owed a removal
    Releasing --> Gone: no prompt and no remaining record names the bytes / hold let go
    Releasing --> Kept: a prompt or another artifact's record names the same bytes / hold kept
    Gone --> [*]: lock released
    Kept --> [*]: lock released
    Releasing --> Owed: letting go of a file failed / it stays in the saved owed list
    Owed --> Releasing: the next unpublish in the chat / owed files are let go of first
```

## Why each step is there

- **By id, not by bytes.** Two artifacts can hold the same bytes (the same
  file published under two names). Naming the bytes would delete both; the
  id names exactly one. Unpublish removes every version of that artifact and
  nothing else, so no older version takes its place and no other artifact
  loses a version.
- **The name is free again, the id is not.** A name published after its
  artifact was removed mints a new id at version 1. An id is never reused,
  so a client, a comment or a later publication that names the old id can
  never reach the new artifact.
- **Comments follow their artifact (phase B, not built yet).** Once the
  comment store exists, the same saved change that removes the versions adds
  the artifact's id to the chat's owed comment removals (`comments_owed`),
  and the store drains that list, so a comment never outlives its artifact
  and is never lost to a crash in between. Today no comment can exist, the
  removal writes nothing to the list, and it stays empty.
- **One owner for "this chat holds this file".** The session's records list
  what the chat shows; the attachment store holds the bytes. Unpublish
  removes the records first, then lets go of the hold, both under the
  session lock. A publish of the same name records under that same lock and
  is refused when the hold is gone by then.
- **Who asked.** The saved removal carries the artifact's id and the owner's
  principal, surface and action, so the deletion is attributable even when
  no hold is let go of.
- **Bytes a message still shows.** A person's upload of the very same bytes
  shares the hold. Unpublish keeps the hold while any prompt in the chat or
  any remaining record names that file.
- **A retry.** The removal saves the files it leaves owed a release
  (`unreleased`), and each one let go of is saved as released. If letting go
  fails, the answer is `attachment_cleanup_unavailable` and nothing is lost:
  the next unpublish in the chat lets go of them first. An id that names no
  version is `artifact_not_found`, also when that call finished releases
  owed by an earlier removal: a removal is final, so a retry of one that was
  saved learns that the artifact is gone, and the desktop treats that answer
  as deleted.
- **The client.** The desktop sends the artifact id its view listed, then
  reads the view again; pins and open tabs are pruned by the view, never by
  the answer.

## Bounded rule model

The model ([OutputUnpublish.tla](../../tla/services/gateway/OutputUnpublish.tla))
has two artifacts that can share bytes, a newer version of one of them, an
unpublish of either asked at most twice, a person's upload that may name the
shared bytes, and a publish racing the unpublish. It checks that every
recorded file is held, that bytes a prompt names are never let go, that no
hold is forgotten, that an unpublish takes only its own artifact
(`OnlyItsArtifact`), that a removed artifact is never listed again
(`GoneNeverListed`), that its comments are owed a removal in the same change
(`CommentsFollowArtifact`, which the code meets only from phase B), and that a finished unpublish leaves nothing of
it. The negative controls are in
[output-unpublish.mjs](../../../../scripts/state-docs/probes/output-unpublish.mjs).
