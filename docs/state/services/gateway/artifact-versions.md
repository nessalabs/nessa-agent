---
id: gateway-artifact-versions
title: Artifact ids and versions
kind: statechart
status: implemented
parent: gateway
summary: The first record of a published name mints a random artifact id; each
  later record of that name is its next version. Write receipts answer a retry
  before anything else is decided, and ids are never reused.
sources:
  - crates/nessa-sdk/src/application/agent_execution/sessions/artifacts.rs
  - crates/nessa-sdk/src/application/agent_execution/sessions/manager.rs
  - crates/nessa-conversation/src/application/service/publish_file.rs
  - crates/nessa-conversation/src/application/service/artifacts.rs
  - design/features/desktop/chat-artifacts.md
sourceRevision: "83015c4f2023d46d95db44435a0ec70b66c3cced"
diagramLinks: {}
model:
  spec: tla/services/gateway/ArtifactVersions.tla
  config: tla/services/gateway/ArtifactVersions.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-10T06:18:01.090Z
  config: tla/services/gateway/ArtifactVersions.cfg
  modelDigest: 33f3556ff85778537d79c35520aff9d67bc584eb8cfd3a7a512d8725bcb969e1
  states: 332
  held:
    - VersionsDense
    - RetryNoDuplicate
    - RetryAnswersFirst
    - IdNeverReused
    - ChatCapHolds
  broke: []
  unchecked: []
---
# Artifact ids and versions

An artifact is a published name in a chat. Its first record mints an
`ArtifactId` (128 random bits, never reused); each later record of the same
name is the next version, 1, 2, 3 and on, at most 200. A name published again
after its artifact was removed is a new artifact. The plan is
[chat artifacts](../../../../design/features/desktop/chat-artifacts.md).

```mermaid
stateDiagram-v2
    [*] --> Receipt: write asked, session lock taken
    Receipt --> Answered: a receipt for this request / its first answer
    Receipt --> Decide: no receipt
    Decide --> Refused: artifact_not_found, stale_version, replace_required, not_a_document, version_cap, quota, outputs_full
    Decide --> Minted: first record of the name / new id, version 1
    Decide --> Appended: the name's newest is listed / same id, next version
    Minted --> [*]: record and receipt saved together
    Appended --> [*]: record and receipt saved together
    Refused --> [*]
    Answered --> [*]
```

## What is built

Ids, versions, the identity rule on every record and on read-back (a record
whose id and version do not follow the records before it is refused, and a
saved one is corrupt), the 200-version cap (`version_cap`), and the chat's
1,024-record cap (`outputs_full`). A publish of the same bytes as the name's
newest record, under the same lease, turn and person, is answered with that
record and adds nothing, as before
([Publish the same file again](attachments/publish-the-same-file-again.md)).

**Receipts.** An accepted write that names its request (a person's
`requestId`, an agent's tool call id) saves a receipt `(principal, request) →
(id, version)` in the same session record as the version, so the two are
saved together or not at all. A write is looked up in the receipts before
anything else is decided, under the session lock, and a match is answered with
the first answer. Receipts outlive the artifact: a retry after an unpublish is
still answered first. A chat keeps its newest 4,096 receipts
(`artifact.write_receipts`); the oldest is let go of past that. A retry of a
request whose receipt is gone is decided again as a new write, and it cannot
make a duplicate: a person's revise names its base, which is no longer the
newest, so it is refused `stale_version`; an agent's call ended with its
lease, so its retry is refused before it reaches the receipts.

**Person source.** A record `artifact.revise` writes has `source: person`. It
is never the first record of a name (refused on write and on read-back).

**Quota.** The distinct files a chat's artifacts hold together are at most
512 MiB (`artifact.held_bytes`); a write that adds a new file past that is
refused `quota` and recorded nowhere. A file already held counts once.

**Who reads.** `artifact.get` and `artifact.versions` follow
`conversation.read`: the gateway's read admission, then the policy's
`conversation.read` on the chat. A chat read through a peer grant is
admitted by that grant, the same way artifact comments are read. Writes
(`artifact.revise`) stay with the owner.

**The change number** of an artifact is its newest version plus its comment
changes; its removal is announced with that number
plus one. The chat's view subscription compares each artifact's (version,
change) with what it last sent and sends `artifact.changed` with kind
`version`, `comments` or `unpublished`; the first read of a subscription only
sets what it compares against.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `VersionsDense` | The versions of one artifact are 1, 2, 3 with no gap. |
| `RetryNoDuplicate` | One request makes at most one record, whatever is retried. |
| `RetryAnswersFirst` | A retried request is answered with its first answer, before any other check. |
| `IdNeverReused` | An id minted once is never minted again, deleted artifacts included. |
| `ChatCapHolds` | The chat's records never pass its cap. |

The negative controls are in
[artifact-versions.mjs](../../../../scripts/state-docs/probes/artifact-versions.mjs).
