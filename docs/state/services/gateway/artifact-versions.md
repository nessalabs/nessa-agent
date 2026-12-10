---
id: gateway-artifact-versions
title: Artifact ids and versions
kind: statechart
status: mixed
parent: gateway
summary: The first record of a published name mints a random artifact id; each
  later record of that name is its next version. Write receipts answer a retry
  before anything else is decided, and ids are never reused.
sources:
  - crates/nessa-sdk/src/application/agent_execution/sessions/artifacts.rs
  - crates/nessa-sdk/src/application/agent_execution/sessions/manager.rs
  - crates/nessa-conversation/src/application/service/publish_file.rs
  - design/features/desktop/chat-artifacts.md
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
    Decide --> Refused: artifact_not_found, stale_version, version_cap, outputs_full
    Decide --> Minted: first record of the name / new id, version 1
    Decide --> Appended: the name's newest is listed / same id, next version
    Minted --> [*]: record and receipt saved together
    Appended --> [*]: record and receipt saved together
    Refused --> [*]
    Answered --> [*]
```

## What is built and what is not

Built: ids, versions, the identity rule on every record and on read-back (a
record whose id and version do not follow the records before it is refused,
and a saved one is corrupt), the 200-version cap (`version_cap`), and the
chat's 1,024-record cap (`outputs_full`). A publish of the same bytes as the
name's newest record, under the same lease, turn and person, is answered
with that record and adds nothing, as before
([Publish the same file again](attachments/publish-the-same-file-again.md)).
A record a person wrote (`source: person`) is refused on write and on
read-back until `artifact.revise` is served.

Not built yet: write receipts keyed by (chat, request or tool call id) that
outlive the artifact, base and `replace` on `publish_file`, `edit_artifact`
and `artifact.revise`. Until then those methods answer `method_unavailable`.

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
