---
id: gateway-follow
title: Follow changes across lost connections
kind: statechart
status: mixed
parent: gateway
summary: A caller loops over the changes of one thing. Lost connections, a slow
  loop and forgotten changes are handled below it.
sources:
  - design/features/gateway/following.md
  - crates/nessa-gateway/src/product/subscription/target.rs
  - packages/nessa-client/src/domain/model/follow.ts
  - packages/nessa-client/src/application/following.ts
  - crates/nessa-gateway/src/product/following/connection.rs
  - packages/nessa-client/src/application/connection-follows.ts
diagramLinks: {}
model:
  spec: tla/services/gateway/FollowChanges.tla
  config: tla/services/gateway/FollowChanges.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-23T09:17:09.813Z
  config: tla/services/gateway/FollowChanges.cfg
  modelDigest: 825ac84d86c5d196ece381b48d737a1e37412e0ae72232136da0e019423b66c3
  states: 1491
  held:
    - NoGapAndNoRepeat
    - NothingLost
    - OneStartPerLoss
    - NothingReadAfterRevoke
    - OnlyARefusalIsThrown
    - ThrowsLast
    - Bounded
    - NeverStuck
    - Arrives
  broke: []
  unchecked: []
---
# Follow changes across lost connections

A caller follows one thing, such as a chat, and gets its changes in a loop. This
page follows one such loop on both sides: what the caller's side keeps, and what
the gateway keeps for it. The agents are followed this way. The other things are not yet:
their screens still do this work themselves.

```mermaid
stateDiagram-v2
    [*] --> Opening
    Opening --> Live: the start is complete
    Live --> CatchingUp: more changes wait than there is room for / stop on the gateway
    Live --> CatchingUp: the gateway let go
    CatchingUp --> Opening: the caller took what waited / open from its last change
    Opening --> Waiting: connection lost
    Live --> Waiting: connection lost
    CatchingUp --> Waiting: connection lost
    Waiting --> CatchingUp: connected again
    Opening --> Ended: refused
    Live --> Ended: refused, once the caller took what waited / throw
    Live --> Ended: the caller left / stop on the gateway
    CatchingUp --> Ended: the caller left
    Waiting --> Ended: the caller left
    Ended --> [*]
```

## One rule for every interruption

Changes that arrived and were not yet taken always go on, without a hole, from the
last change the caller took. Any interruption stops adding to them. When the
caller has taken them all, the follow opens again after the last one it took. A
lost connection, a slow caller and a gateway that let go differ only in who
noticed. That is why the model has one state, `between`, for catching up and
waiting, and tells them apart by whether there is a connection.

A slow caller is therefore never fed from memory: at most 16 changes wait. It
always gets further, because it took what waited before the follow opens again.

## Which place still counts

A place names two things: which history it belongs to and how far it got there. The
source that made it goes on from it only when both answers are yes. Otherwise it sends
one fresh start, marked `whole`, which replaces what the caller holds and what waits.

| Question | When the answer is no |
|---|---|
| Is it this history? | The store was recreated or restored, or what the caller may read of it is different |
| Are the changes after it still kept? | Old changes were trimmed |

After a restore the history must have a new name. Without one, new changes can pass the old
place, and then nothing tells the two histories apart. A control shows it. A source also turns down a place newer than its newest
change. That catches a store put back by hand without a new name for as long as it is
behind, and the model does not need it.

[How a long start is sent](follow-start.md), [facts that have no place](follow-live.md)
and [how opens and stops find each other](follow-places.md) have their own pages.

## Refused

A refusal ends the follow and is thrown, after the changes that came before it. A
lost connection is never thrown. The gateway says with each ending whether to come
back. A busy store, a full queue or a change that could not be written says so, and the
follow waits and opens again. An ending is written by a deadline or the socket closes,
so the caller never stays live on a follow that is gone. A control shows that case.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `NoGapAndNoRepeat` | What waits goes on from the last change taken, with no hole and nothing twice, unless it is a fresh start. |
| `NothingLost` | A change that is not a fresh start was sent from a place that still counts. |
| `OneStartPerLoss` | The caller gets one fresh start at first and at most one each time its place stops counting. |
| `NothingReadAfterRevoke` | Nothing is read for a caller after its access was taken away. |
| `OnlyARefusalIsThrown` | Nothing but a refusal is thrown. |
| `ThrowsLast` | A refusal is thrown only after the caller took what waited. |
| `Bounded` | No more waits than there is room for. |
| `NeverStuck` | When nothing is left to do, the caller holds the newest change, or was refused. |
| `Arrives` | Once changes and faults stop, the caller holds the newest change, or was refused. |

The checked size is two changes, room for one, and two faults: changes forgotten,
the store replaced, access taken away, the connection lost, or the gateway letting
go. Run by hand, four changes with room for two, and three changes with three
faults, hold too. `Arrives` assumes that a connection comes back and that the caller
goes on taking. The model has no clock, and a chat's picture, which is always sent
whole, needs only the last two rules. What the gateway does for each change is on
[another page](follow-batch.md).

The controls are in
[follow.mjs](../../../../scripts/state-docs/probes/follow.mjs).
