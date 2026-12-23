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
  date: 2026-12-10T08:43:50.075Z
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
text, 20 writes per author per 60 seconds, a plugin counted apart from its person.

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
commented version's bytes, outside any lock and off the async runtime; only
Markdown versions up to 4 MiB take an anchor (`anchorable`, `anchor_admitted`
and `outdated` in the domain). Last, the write runs inside
`SessionManager::with_listed_artifact`, which holds the conversation's session
lock for exactly one comment store transaction: if the artifact is no longer
listed, or no longer has the commented version, the answer is
`comment_target_gone`. The session's list is the one authority on whether an
artifact exists; the store keeps no artifact tombstone of its own. Lock order
is always the session lock, then the comment store, never the reverse
([change numbers](artifact-change-numbers.md)).

Inside the store transaction, the first statement upserts the chat's row
and the second the author's row. On Postgres these row locks put every
write of one chat, and every write of one author, in one order, so a chat
delete and the per-author rate window cannot be raced past at read
committed. The lock order inside the store is chat row, then author row.

Who wrote a comment is the session's principal: the owner or the person a
comment or use share admitted. Opening the chat is asked of the owner. A
paired peer reads comments when its grant allows reading artifacts
(`grant.artifact_read`), and never writes them: no grant permits it. Each
author's rate rows are pruned by that author's own writes, under the
author's row lock.
A retry is keyed by the chat, that principal and the request id; it
answers the thread as it stands and writes nothing. A retry that names
another artifact or asks something else answers `idempotency_conflict`.
Each comment write publishes a live change for the chat.

A read of an open chat runs under the same lock. A read of a chat that is
not open does not open it: it lists the artifact from the committed records,
reads the store, then lists it again, and reads under the lock instead when
the chat opened meanwhile or the listing moved.
A thread on an older version is outdated when its quote is not in the
newest version; a newest version that is not Markdown or is over 4 MiB can
hold no anchor, so those threads show as outdated. Threads on the newest
version are never outdated, and their reads skip the newest version's bytes.

When an artifact is removed, its id joins `comments_owed` in the same saved
change. Unpublish and every comment write then ask the store to delete the
artifact's threads, replies and receipts, and record
`SessionChange::ArtifactCommentsRemoved`, which takes the id off the list. A
failed removal stays owed and is tried again on the next of either. The
store keeps the artifact's row with its change count, so the
[change number](artifact-change-numbers.md) keeps rising.

A chat delete erases every comment of the chat and marks the chat's row
erased in the store, which refuses later writes in the store's own
transaction ([chat delete](artifact-comments-chat-delete.md)).

Answers are paged so every one fits the 64 KiB frame. `artifact.comments`
answers threads in creation order, filled up to 48 KiB
(`ArtifactCommentLimits::PAGE_BYTES`, text and author ids counted at their
JSON-escaped size, with room for the author's display name),
with each thread's newest replies that fit; `next` names where the next page
starts; a page holds at most 32 threads. A thread with replies left out names them with `earlier`, and
`artifact.replies` pages them, newest that fit, oldest first. Cursors are
positions in creation order: threads and replies are only added until their
artifact goes, so a cursor stays valid. Every page carries the change number:
later pages at the same number extend the view, and a reader whose pages
carry different numbers starts again from the first page. A write answers
the thread head, the reply it wrote if any, and the reply count. That answer
acknowledges the write, a retried one included, which answers the thread as
it stands now; it is never merged into a view, because a retry or another
writer's change in between would make a merge skip or repeat a change. A
reader whose shown number is lower than an answer's or an event's lists the
threads again. Text, quotes and context never hold a NUL, which
Postgres cannot store.
`ArtifactCommentStore::change_counts` gives each artifact's comment change
count, for the `artifact.changed` index.

Status: implemented. The store is a fenced SQL store opened by the leader
(`artifact-comments.sqlite3` locally, schema `artifactcomments` on Postgres).
Read-back refuses stored rows outside the caps as corrupt, and a corrupt
store answers `storage` rather than `unavailable`. An answer that still went
over the frame would answer `response_too_large`.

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
