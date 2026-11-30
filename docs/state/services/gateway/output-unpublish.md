---
id: gateway-output-unpublish
title: Delete a file a chat published
kind: statechart
status: implemented
parent: gateway
summary: The owner's artifact.unpublish removes every record of one
  published file and lets go of its held bytes under the chat's session
  lock, unless a message the person sent still shows the same bytes.
sources:
  - crates/nessa-conversation/src/application/service/unpublish.rs
  - crates/nessa-sdk/src/application/agent_execution/sessions/manager.rs
  - crates/nessa-attachments/src/application/service.rs
  - crates/nessa-gateway/src/product/socket.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/OutputUnpublish.tla
  config: tla/services/gateway/OutputUnpublish.cfg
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
    Removing --> Releasing: ArtifactRemoved saved, every record of the file gone
    Releasing --> Gone: no prompt names the bytes / hold let go, bytes erased when nothing else holds them
    Releasing --> Kept: a prompt names the same bytes / hold kept
    Gone --> [*]: lock released
    Kept --> [*]: lock released
    Releasing --> Removing: letting go failed / owner asks again
```

## Why each step is there

- **One owner for "this chat holds this file".** The session's records list
  what the chat shows; the attachment store holds the bytes. Unpublish
  removes the records first, then lets go of the hold, both under the
  session lock. A publish of the same file records under that same lock and
  is refused when the hold is gone by then, so a record never names bytes
  the chat no longer holds.
- **Bytes a message still shows.** A person's upload of the very same bytes
  shares the hold. Unpublish keeps the hold while any prompt in the chat
  names that file; only the records go.
- **A retry.** If letting go fails after the records are saved, the answer
  is `artifact_erase_incomplete` and nothing is lost: asking again finds no
  record, and lets go of a hold no record and no prompt names. A file
  neither recorded nor held is `artifact_not_found`.
- **The client.** The desktop drops the file's open tab and its pin when the
  view it reads next no longer lists the file (pins and tabs are pruned by
  the view, never by the answer, so a slower answer cannot remove a file
  published again since).

## Bounded rule model

One file, two publishes, an unpublish asked at most twice, a person's
upload naming the same bytes, and reads. It checks that every recorded file
is held, that bytes a prompt names are never let go, and that a finished
unpublish with nothing published since leaves the file neither recorded nor
held (unless a prompt names it). It abstracts the store's blob erasure (the
store already erases bytes no hold names) and audit records. The negative
controls are in
[gateway-host.mjs](../../../../scripts/state-docs/probes/gateway-host.mjs).
