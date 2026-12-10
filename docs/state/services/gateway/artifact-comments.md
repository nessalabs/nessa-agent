---
id: gateway-artifact-comments
title: Comments on an artifact
kind: statechart
status: proposed
parent: gateway
summary: Comment threads live in their own gateway store keyed by conversation
  and artifact; every write names a listed artifact, replies name an existing
  thread, caps hold, retries make one write, and nothing is written for a
  removed artifact.
sources:
  - design/features/desktop/chat-artifacts.md
  - protocol/product/v1.json
  - crates/nessa-sdk/src/application/agent_execution/sessions/storage.rs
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

When an artifact is removed, its id is owed a comment removal in the same
saved change (`comments_owed`). The store drains that list, keeps a
tombstone for the artifact, and refuses every later write for it in its own
transaction.

Status: proposed. The methods exist in the schema and are answered
`method_unavailable`; the owed list exists in the session snapshot, is
validated on read-back and stays empty until the store is built.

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
