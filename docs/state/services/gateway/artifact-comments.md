---
id: gateway-artifact-comments
title: Comments on an artifact
kind: statechart
status: implemented
parent: gateway
summary: Comment threads live in their own gateway store keyed by conversation
  and artifact; every write names a listed artifact, replies name an existing
  thread, caps hold, retries make one write, and nothing is written for a
  removed artifact.
sources:
  - design/features/desktop/chat-artifacts.md
  - protocol/product/v1.json
  - crates/nessa-sdk/src/application/agent_execution/sessions/storage.rs
  - crates/nessa-sdk/src/application/agent_execution/sessions/manager.rs
  - crates/nessa-conversation/src/domain/artifact_comments.rs
  - crates/nessa-conversation/src/infrastructure/artifact_comments.rs
  - crates/nessa-conversation/src/application/service/artifact_comments.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/ArtifactComments.tla
  config: tla/services/gateway/ArtifactComments.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-10T07:22:37.910Z
  config: tla/services/gateway/ArtifactComments.cfg
  modelDigest: 50b58929f4ad0749b91038715c45a8f22f9d9ca696021fbbcc19f2853591bfdb
  states: 1166
  held:
    - CommentsNameListedArtifact
    - RepliesOnExistingThread
    - LimitsHold
    - NothingAfterGone
    - RetryNoDuplicate
  broke: []
  unchecked: []
---
# Comments on an artifact

`artifact.comment`, `artifact.reply` and `artifact.resolve` write threads on
one artifact; `artifact.comments` reads them. Each write carries a request id.
An anchor is a quote of the commented version's stored bytes (at most 2 KiB)
with 32 characters either side, found again in newer versions or shown as
outdated. Caps: 500 threads per artifact, 50 replies per thread, 4 KiB of
text, 20 writes per author per 60 seconds.

```mermaid
stateDiagram-v2
    [*] --> Asked: comment, reply or resolve
    Asked --> Answered: a receipt for this request / its first answer
    Asked --> Refused: comment_target_gone, quota, rate_limited
    Asked --> Written: the artifact is listed and not removed / write and receipt in one transaction
    Written --> [*]
    Refused --> [*]
    Answered --> [*]
```

A write is checked twice. Before anything is read, an artifact the chat does
not list answers `artifact_not_found`. The anchor is then checked against the
commented version's bytes, outside any lock. Last, the write runs inside
`SessionManager::with_listed_artifact`, which holds the conversation's session
lock for exactly one comment store transaction: if the artifact is no longer
listed, or no longer has the commented version, the answer is
`comment_target_gone`. The session's list is the one authority on whether an
artifact exists; the store keeps no artifact tombstone of its own. Lock order
is always the session lock, then the comment store, never the reverse
([change numbers](artifact-change-numbers.md)).

When an artifact is removed, its id joins `comments_owed` in the same saved
change. After the removal, unpublish asks the store to delete that artifact's
threads, replies and receipts, then records
`SessionChange::ArtifactCommentsRemoved`, which takes the id off the list. A
failed removal stays owed and is tried again on the next unpublish. The store
keeps the artifact's row with its change count, so the
[change number](artifact-change-numbers.md) keeps rising.

A chat delete erases every comment of the chat and leaves a chat tombstone
in the store, which refuses later writes in the store's own transaction
([chat delete](artifact-comments-chat-delete.md)).

A retry with the same request id, from the same principal, answers the thread
as it stands, from the receipt, and writes nothing. Each comment write
publishes a live change for the chat.

Status: implemented. The store is a fenced SQL store opened by the leader
(`artifact-comments.sqlite3` locally, schema `artifactcomments` on Postgres).
Read-back refuses stored rows outside the caps as corrupt.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `CommentsNameListedArtifact` | Every thread names an artifact that is listed. |
| `RepliesOnExistingThread` | Every reply is on a thread that exists. |
| `LimitsHold` | Thread and reply caps hold. |
| `NothingAfterGone` | Nothing is written for a removed artifact. |
| `RetryNoDuplicate` | One request makes at most one write. |

The negative controls are in
[artifact-comments.mjs](../../../../scripts/state-docs/probes/artifact-comments.mjs).
