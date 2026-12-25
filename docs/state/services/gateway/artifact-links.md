---
id: gateway-artifact-links
title: Keep an artifact when its chat is deleted
kind: statechart
status: proposed
parent: gateway
summary: Deleting a chat takes away its links and keeps its artifacts, unless
  the person asked for them to go and no other chat has them.
sources:
  - design/features/gateway/artifact-store.md
diagramLinks: {}
model:
  spec: tla/services/gateway/ArtifactLinks.tla
  config: tla/services/gateway/ArtifactLinks.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-22T20:19:35.461Z
  config: tla/services/gateway/ArtifactLinks.cfg
  modelDigest: 4c87c8ef8e5a9f317cc8db734bdf2f3cdae0bdb732151848201aeddb9a9d3f8a
  states: 1211
  held:
    - GoneOnlyWhenAsked
    - AskedIsDone
    - GoneChatHoldsNothing
    - NothingAfterGone
  broke: []
  unchecked: []
---
# Keep an artifact when its chat is deleted

An artifact belongs to its owner, and chats link to it. Deleting a chat takes
the link away. The person can tick "Delete its artifacts too", which deletes
those linked to no other chat.

```mermaid
stateDiagram-v2
    [*] --> Linked: first version, published from a chat
    Linked --> Linked: linked from another chat / unlinked from one of several
    Linked --> Unlinked: its last chat deleted, artifacts kept / unlinked by hand
    Unlinked --> Linked: linked from a chat
    Linked --> Gone: its last chat deleted, artifacts too / deleted by a person
    Unlinked --> Gone: deleted by a person
    Gone --> Gone: any later write, link or comment / not found
```

- The choice is written in the same record as the chat's deletion. A
  deletion that is carried on after a stop reads it from there.
- The store does its part in one transaction: it marks the chat gone, takes
  its links away, and deletes the artifacts the choice covers. Asked again
  it changes nothing.
- Every transaction locks the chat's row first, then the artifacts' rows in
  the order of their ids. A link from another chat therefore comes before the
  deletion reads the links, or finds the artifact gone.
- A write from a chat reads the store's mark in its own transaction, so one
  that checked the chat before the deletion is refused.
- Each transaction gives the artifact its next change number, the removal
  too.
- A link made or taken away by hand is asked once, as
  [Link and unlink by hand](artifact-link-requests.md) says.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `GoneOnlyWhenAsked` | An artifact goes only when a person deleted it, or ticked the choice for the only chat it was in. |
| `AskedIsDone` | A ticked choice leaves no artifact that was in that chat alone. |
| `GoneChatHoldsNothing` | A deleted chat has no link, and no write from it is taken. |
| `NothingAfterGone` | A deleted artifact has no link and no comment. |

The negative controls are in
[artifact-store.mjs](../../../../scripts/state-docs/probes/artifact-store.mjs).
