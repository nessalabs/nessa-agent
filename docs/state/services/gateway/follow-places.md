---
id: gateway-follow-places
title: Several follows on one connection
kind: statechart
status: proposed
parent: gateway
summary: Each open has a number of its own, chosen by the client, so follows of
  one thing stay apart and a stop frees its place in time.
sources:
  - design/features/gateway/following.md
  - packages/nessa-client/src/presentation/subscription-gate.ts
  - crates/nessa-gateway/src/product/subscription/connection.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/FollowPlaces.tla
  config: tla/services/gateway/FollowPlaces.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-23T08:32:02.090Z
  config: tla/services/gateway/FollowPlaces.cfg
  modelDigest: 428f3011eaed21240b3ebdb09e7fc4753a3ba3671dc9696cc2e217c8a4eeddab
  states: 1394
  held:
    - ServesWhatIsFollowed
    - AlwaysAPlace
    - OnlyMyChanges
  broke: []
  unchecked: []
---
# Several follows on one connection

One connection carries many follows, and two may follow the same thing. This page
follows how they stay apart. It is a design.

```mermaid
sequenceDiagram
    participant A as First caller
    participant B as Second caller
    participant Gateway
    A->>Gateway: Open 1, this chat
    B->>Gateway: Open 2, the same chat
    Gateway-->>A: Change for 1
    A->>Gateway: Stop 1
    A->>Gateway: Open 3, the same chat
    Note over Gateway: Stop 1 frees its place before open 3 needs it
    Gateway-->>B: Change for 2
```

The client numbers each open before it sends it. It knows the number before any
change can arrive, so no change has to be kept until an answer names it, and an
open can be stopped before it is answered. A number is used once on a connection,
so a late change of an earlier open is dropped. The gateway handles opens and
stops in the order they were sent.

Whenever the client gives up an open, it sends a stop for that number. It does so
when the caller leaves, when more changes wait than there is room for, and when no
answer came in time. A stop for an open that already ended does nothing. A lost
connection ends every follow on it at both ends.

This replaces two things in today's client: keeping frames that came before the
answer, and holding back the next open of the same thing until the last one closed.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `ServesWhatIsFollowed` | When no open or stop is on its way, the gateway follows nothing a caller gave up; when nothing at all is, exactly what callers follow. |
| `AlwaysAPlace` | Callers within the limit are never refused for want of a place. |
| `OnlyMyChanges` | A caller takes only changes of its own open. |

Checked with two callers, two places, three opens and one fault: a lost connection, or
the gateway ending a follow. More callers than places are refused
`follow_limit_reached`, which is outside the model.

The controls are in
[follow.mjs](../../../../scripts/state-docs/probes/follow.mjs).
