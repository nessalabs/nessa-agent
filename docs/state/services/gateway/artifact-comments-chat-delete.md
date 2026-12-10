---
id: gateway-artifact-comments-chat-delete
title: Comments when their chat is deleted
kind: statechart
status: implemented
parent: gateway
summary: A chat's delete removes its artifact comments through the existing
  conversation-delete release owner, with a per-chat tombstone that refuses any
  later comment write for the chat.
sources:
  - design/features/desktop/chat-artifacts.md
  - crates/nessa-conversation/src/application/service.rs
  - crates/nessa-conversation/src/infrastructure/artifact_comments.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/CommentsChatDelete.tla
  config: tla/services/gateway/CommentsChatDelete.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-10T07:22:36.908Z
  config: tla/services/gateway/CommentsChatDelete.cfg
  modelDigest: 28f5c857f5c1bfdf3c2897abd302d8ca89a186c018348fa831f9fd451d643e7a
  states: 181
  held:
    - CommentsFollowChat
    - NothingAfterChatGone
  broke: []
  unchecked: []
---
# Comments when their chat is deleted

Deleting a chat releases what it holds through the conversation-delete
release owner. The comment store is one more thing it releases: the store
writes a per-chat tombstone and removes every thread of the chat in one
transaction, and refuses any comment write that arrives for the chat later.

```mermaid
stateDiagram-v2
    [*] --> Live
    Live --> Deleting: conversation.delete
    Deleting --> Gone: tombstone and removal in one transaction
    Gone --> Gone: a late comment write / comment_target_gone
```

The release is one of the deletion's steps (`finish_deletion_steps`); a
failed erase is reported in `DeletionFailures::comments` and the delete is
carried on, like any other step, until it succeeds. The erase first marks
the chat's row erased, and every comment write first upserts that row, so
on Postgres a write and the erase wait for each other rather than
interleave. A chat delete does not
take the session lock, so the chat tombstone, not the session's artifact
list, is what refuses a write racing the delete.

Status: implemented.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `CommentsFollowChat` | No comment of a deleted chat remains. |
| `NothingAfterChatGone` | No comment is written for a deleted chat. |

The negative controls are in
[artifact-comments.mjs](../../../../scripts/state-docs/probes/artifact-comments.mjs).
