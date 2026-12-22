---
id: gateway-artifact-owner
title: Move an artifact with its chat to a new owner
kind: statechart
status: proposed
parent: gateway
summary: The chat's owner decides whose the artifacts made in it are. They
  follow the chat, also when a transfer stops halfway.
sources:
  - design/features/gateway/artifact-store.md
diagramLinks: {}
model:
  spec: tla/services/gateway/ArtifactOwner.tla
  config: tla/services/gateway/ArtifactOwner.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-22T15:29:40.154Z
  config: tla/services/gateway/ArtifactOwner.cfg
  modelDigest: 38f3b6a2b0fd2ba9373222a16529c5ef6e705d9d051cf6a897c979ec254011e0
  states: 600
  held:
    - OneDocument
    - AskedToGoGoes
    - OwnerFollowsChat
  broke: []
  unchecked: []
---
# Move an artifact with its chat to a new owner

The chat's record and the artifact store are two databases. The chat's record
says who owns the chat. The artifacts made in it have the same owner, and a
transfer writes the chat first and its artifacts second.

```mermaid
stateDiagram-v2
    [*] --> Together: first version, published from a chat
    Together --> Behind: the chat has its new owner
    Behind --> Together: the artifacts follow
    Behind --> Behind: the second step failed, or the gateway stopped
    Behind --> Together: transfer asked again / a change from the chat / chat deleted
    Together --> [*]: chat deleted, artifacts too
```

- A change made from a chat (a publish, a person's new version, an unpublish,
  an app's save) holds `OwnersSteady` from reading the chat's owner until the
  store answered, also when whoever asked has gone: a change that was let in
  runs to its end on its own. A transfer waits for it, and so does the end of
  the agent's lease.
- Such a change, and the chat's deletion, first give the chat's owner what was
  made in the chat. A publish and the deletion do it in the transaction that
  does the rest.
- A chat with a deletion recorded does not change owner. Its artifacts are
  settled when the store is told of the deletion.

Between a failed second step and the next change, deletion or repeated transfer
the artifacts stay with the old owner, who could read them before.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `OneDocument` | A new version by name never becomes a second artifact beside the first. |
| `AskedToGoGoes` | Artifacts that were to go with the chat are gone once the store was told. |
| `OwnerFollowsChat` | After a change or a deletion the chat's owner has what was made in it. |

The negative controls are in
[artifact-store.mjs](../../../../scripts/state-docs/probes/artifact-store.mjs).
