---
id: gateway-output-unpublish
title: Delete a file a chat published
kind: statechart
status: implemented
parent: gateway
summary: The owner's artifact.unpublish removes every record of one published
  file and of the names it was published under, and lets go of the held bytes
  under the chat's session lock, unless a message the person sent or a remaining
  record still shows the same bytes.
sources:
  - crates/nessa-conversation/src/application/service/unpublish.rs
  - crates/nessa-sdk/src/application/agent_execution/sessions/manager.rs
  - crates/nessa-sdk/src/application/agent_execution/sessions/artifacts.rs
  - crates/nessa-attachments/src/application/service.rs
  - crates/nessa-gateway/src/product/socket.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/OutputUnpublish.tla
  config: tla/services/gateway/OutputUnpublish.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-11-30T13:42:37.671Z
  config: tla/services/gateway/OutputUnpublish.cfg
  modelDigest: 35d4ea578937fe0e6c6fa3f2968f19550750049e85993fcbec75affdbdace1de
  states: 1833
  held:
    - TypeOK
    - RecordedIsHeld
    - NamedIsHeld
    - UnpublishLeavesNothing
    - NoHoldForgotten
  broke: []
  unchecked: []
---
# Delete a file a chat published

Delete in the Outputs view's ⋯ menu asks the gateway for
`artifact.unpublish { conversationId, digest, mimeType, size }`. Only the
chat's owner may (manifest grant `conversation.write`, Cedar action
`artifact.unpublish`, no rule for paired readers, not on the owner's
phone). A file is the three facts together, as `artifact.read` names it.

```mermaid
stateDiagram-v2
    [*] --> Listed
    Listed --> Removing: artifact.unpublish / session lock taken
    Removing --> Releasing: ArtifactRemoved saved, every record of the file and of its names gone
    Releasing --> Gone: no prompt and no remaining record names the bytes / hold let go, bytes erased when nothing else holds them
    Releasing --> Kept: a prompt or a remaining record names the same bytes / hold kept
    Gone --> [*]: lock released
    Kept --> [*]: lock released
    Releasing --> Owed: letting go of a file failed / it stays in the saved owed list
    Owed --> Releasing: the next unpublish in the chat / owed files are let go of first
```

## Why each step is there

- **One owner for "this chat holds this file".** The session's records list
  what the chat shows; the attachment store holds the bytes. Unpublish
  removes the records first, then lets go of the hold, both under the
  session lock. A publish of the same file records under that same lock and
  is refused when the hold is gone by then, so a record never names bytes
  the chat no longer holds.
- **The entry the person sees.** Outputs lists the newest record of each
  name, so a file published again under the same name replaces the older
  one. Unpublish removes every record of the file and every record under a
  name one of them had, so no older version takes its place. Each removed
  file's hold goes unless a record under another name still shows it.
- **Who asked.** The saved removal carries the owner's principal, surface
  and action, so the deletion is attributable even when no hold is let go
  of; each hold let go of is audited by the attachment store with the same
  caller.
- **Bytes a message still shows.** A person's upload of the very same bytes
  shares the hold. Unpublish keeps the hold while any prompt in the chat
  names that file; only the records go.
- **A retry.** The removal saves, with the records it takes, the files it
  leaves owed a release (`unreleased` in the session snapshot), and each one
  let go of is saved as released. If letting go fails, the answer is
  `artifact_erase_incomplete` and nothing is lost: the failed files stay
  owed, across a restart too, and the next unpublish in the chat lets go of
  them first. An older version whose record is already gone is still owed,
  so it is never forgotten. An owed file a record or prompt owns again is
  dropped from the list, not let go of. Changes left from a save that failed
  are saved before any hold is let go of. A file neither recorded, owed nor
  held is `artifact_not_found`.
- **The client.** The desktop drops the file's open tab and its pin when the
  view it reads next no longer lists the file (pins and tabs are pruned by
  the view, never by the answer, so a slower answer cannot remove a file
  published again since).

## Bounded rule model

Two files and three publishes: one file under two names, and a newer
version of one of those names. An unpublish of either file is asked at most
twice, and a person's upload may name the shared bytes. It checks that
every recorded file is held, that bytes a prompt names are never let go,
that no hold is forgotten (each held file is owned by a prompt or a record,
on its way to a record, or owed; a release may fail on the first try), and
that a finished unpublish with nothing published since leaves the file
unrecorded, no older version under its names, and the bytes held only when
a prompt names them or they are still owed. It abstracts the store's blob erasure (the
store already erases bytes no hold names) and audit records. The negative
controls are in
[gateway-host.mjs](../../../../scripts/state-docs/probes/gateway-host.mjs).
