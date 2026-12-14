---
id: gateway-artifact-ask-thread
title: Ask agent from a comment thread
kind: statechart
status: proposed
parent: gateway
summary: A person asks the agent from a comment thread; the agent replies in
  that thread and may edit the artifact naming the thread as the cause, only
  while its turn is live and the store holds the thread, and the desktop shows
  the agent working while the newest ask is unfinished, from events that may be
  lost or reordered.
sources:
  - crates/nessa-conversation/src/mcp_servers/artifact_tools.rs
  - crates/nessa-conversation/src/application/service/artifact_comments.rs
  - crates/nessa-sdk/src/infrastructure/acp/executions/prompt_content.rs
  - src/desktop/workspace/ui/artifacts/artifact-document.tsx
  - src/desktop/workspace/ui/artifacts/artifact-comments.tsx
sourceRevision: "ce0191f05a9b113cf540fb12854dbcbca670ad6e"
diagramLinks: {}
model:
  spec: tla/services/gateway/ArtifactAskThread.tla
  config: tla/services/gateway/ArtifactAskThread.cfg
modelCheck:
  sourceRevision: "ce0191f05a9b113cf540fb12854dbcbca670ad6e"
  checker: tlc-1.7.4
  date: 2026-12-14T06:11:54.504Z
  config: tla/services/gateway/ArtifactAskThread.cfg
  modelDigest: 9a7f5a56933188c8b2a531eeef4e74e159673d3766c06c83e338cfd0dffaef7c
  states: 590
  held:
    - TypeOK
    - WritesFromLiveDelivery
    - LeaseIsCurrent
    - OldestFirst
  broke: []
  unchecked: []
---
# Ask agent from a comment thread

A person asks the agent from a comment thread of an artifact: from a new
comment with Ask on, from a reply with Ask on, from the thread's "Ask agent
to edit" box, or by typing the agent's name in a comment. Each ask is a send
that names the thread ([Ask agent about an artifact](artifact-ask.md) owns
how the ask is kept and rendered). The agent answers in the thread and may
edit the artifact for it.

```mermaid
stateDiagram-v2
    [*] --> Queued: person sends an ask naming the thread [store holds the thread]
    Queued --> Running: oldest queued turn starts [no turn running] / new lease
    Running --> Queued: turn restarts / lease ends
    Running --> Running: reply_to_artifact_comment or edit_artifact with commentId [this delivery's lease is live, store holds the thread]
    Running --> Ended: turn ends / lease ends
    Queued --> Ended: turn stopped before it starts
    Ended --> [*]
```

- **The thread's life is the comment store's.** Replies, resolving and the
  store removing a thread with its artifact are
  [Comments on an artifact](artifact-comments.md). A resolved thread still
  takes replies, the agent's as well as people's; a removed one takes none.
- **The send is checked.** An ask that names a thread is refused unless the
  store holds that thread on that artifact when the gateway takes the send.
- **Each write carries its delivery's lease.** A reply, or an edit naming the
  thread, is written under the session lock only while the lease it carries
  is the chat's live lease (`lease_ended`) and the store holds the thread
  (`comment_target_gone`). A restart or the turn's end ends the lease, so a
  process left over from an earlier delivery writes nothing.
- **Edits record their cause.** An edit that names the thread records it on
  the new version. The thread's "Edited" rows are read from those version
  records, never kept as a copy; that reading is the desktop's tests, not
  this model.
- **Asks run oldest first, one at a time.** Asks queue like any other sends.
- **What the desktop shows** while the agent works is
  [Show the agent working on a thread](../desktop/workspace/artifact-thread-working.md).

Status: proposed, models only. No code yet. The model takes one turn per
ask; PR 1 checks that queued sends naming a thread are not joined into one
turn, or names every ask a joined turn answers. A reply already carries the
execution of the turn that wrote it, which is how the desktop tells which ask
got no reply. One thread is modelled; asks from
other threads share the same queue and change only the order. A restarted
turn's new delivery may reply again after the first delivery's reply; both
are kept, as for any repeated tool call today.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `WritesFromLiveDelivery` | A reply or caused edit lands only from the turn's current, running delivery, into a thread the store still holds. |
| `LeaseIsCurrent` | The chat's live lease always belongs to the current delivery of a running turn. |
| `OldestFirst` | A turn runs only once every older ask's turn has ended. |
| `TypeOK` | Every variable holds a value of its kind. |

`WritesFromLiveDelivery` checks the write's guard against the turn's state;
it can fail only if the lease is wrong, which `LeaseIsCurrent` and the
controls cover.

The negative controls are in
[artifact-ask-thread.mjs](../../../../scripts/state-docs/probes/artifact-ask-thread.mjs).
