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
  date: 2026-12-22T20:45:39.226Z
  config: tla/services/gateway/ArtifactOwner.cfg
  modelDigest: 00934af3d5db8458264428f77f121390fd2c86acb6c626c6248c41c302e18c8d
  states: 705
  held:
    - OneDocument
    - AskedToGoGoes
    - OwnerFollowsChat
    - OnlyItsOwner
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
    Behind --> Together: transfer asked again / any change / chat deleted
    Together --> [*]: chat deleted, artifacts too / deleted by its owner
```

- A change made from a chat (a publish, a person's new version, an app's save) holds `OwnersSteady` from reading the chat's owner until the
  store answered, also when whoever asked has gone: a change that was let in
  runs to its end on its own. A transfer waits for it, and so does the end of
  the agent's lease.
- Such a change, and the chat's deletion, first give the chat's owner what was
  made in the chat. A publish and the deletion do it in the transaction that
  does the rest.
- A change that names the artifact and no chat (a deletion, a link) holds the
  owners in the same way. It asks about the owner the chat has now, also when
  that chat's deletion is recorded, and gives them what was made there before it
  changes anything. One that is refused changes no owner.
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
| `OnlyItsOwner` | A change that names no chat is made only by the person whose artifact it is when it is made. |

The negative controls are in
[artifact-store.mjs](../../../../scripts/state-docs/probes/artifact-store.mjs).
