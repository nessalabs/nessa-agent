---
id: gateway-artifact-link-requests
title: Link and unlink by hand
kind: statechart
status: proposed
parent: gateway
summary: A request to link an artifact to a chat, or to take it out, is carried
  out once. Sent again, it is given its first answer.
sources:
  - design/features/gateway/artifact-store.md
diagramLinks: {}
model:
  spec: tla/services/gateway/ArtifactLinkRequests.tla
  config: tla/services/gateway/ArtifactLinkRequests.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-22T20:19:34.520Z
  config: tla/services/gateway/ArtifactLinkRequests.cfg
  modelDigest: 930b226903231884fd53a358e372603bc49e21ca7b32dedf4b6dc29f03637188
  states: 699
  held:
    - LatestStands
    - OneAnswer
  broke: []
  unchecked: []
---
# Link and unlink by hand

A window that loses the answer to a request sends the request again. By then the
person may have asked for the opposite, and that must stand.

```mermaid
stateDiagram-v2
    [*] --> Out
    Out --> In: a new request to link
    In --> Out: a new request to unlink
    Out --> Out: any request sent again / its first answer
    In --> In: any request sent again / its first answer
```

- The store keeps a request with its answer in the transaction that carries it
  out, also when it changed nothing, and looks there first. It keeps the newest
  4,096 for each artifact.
- A request is one person's, for one artifact and one chat.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `LatestStands` | The link is as the latest request left it. |
| `OneAnswer` | A request gets the same answer however often it is sent. |

The negative controls are in
[artifact-store.mjs](../../../../scripts/state-docs/probes/artifact-store.mjs).
