---
id: gateway-turn-end
title: When a message is finished
kind: statechart
status: implemented
parent: gateway
summary: A message sent to an agent is finished once nothing of it goes on, also
  after a restart and after a usage limit. The gateway decides that in one
  place.
sources:
  - docs/state/tla/services/gateway/TurnEnd.tla
  - design/features/gateway/answer.md
  - crates/nessa-conversation/src/application/service/sending/turn_standing.rs
  - crates/nessa-conversation/src/application/service/sending/settled_turns.rs
  - crates/nessa-gateway-sessions/src/following/turn.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/TurnEnd.tla
  config: tla/services/gateway/TurnEnd.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-25T08:27:37.862Z
  config: tla/services/gateway/TurnEnd.cfg
  modelDigest: 7e603bdb7d66e3ae39be22d1fcf0956e7a65b780f9382c15b5464f27a41157b3
  states: 491
  held:
    - EndedForGood
    - Tells
  broke: []
  unchecked: []
---
# When a message is finished

A program sends a message and wants the answer. The turn that takes the message can
end and the message can still go on: a restart cuts the turn off and the gateway takes
it up again, or the agent hits a usage limit and Nessa sends a continuation later.

```mermaid
stateDiagram-v2
    [*] --> Working: sent
    Working --> WaitsForPerson: the agent asks
    WaitsForPerson --> Working: answered
    Working --> Working: a restart / taken up again
    Working --> Limited: a usage limit
    Limited --> Working: a continuation is planned, sent, or runs
    Limited --> Ended: nothing will continue it
    Working --> Ended: finished, stopped or refused
    Ended --> [*]
```

`Limited` is never told. A reader that finds it asks for the turn's continuation, and
plans it first if that was not done yet, so the moment between the saved limit and the
planned continuation does not look like an end.

| Fact | Owner |
|---|---|
| How a turn ended, and what it answered | the chat's saved history |
| Whether a turn that a restart cut off goes on | the saved history: it is still owed |
| Whether a turn that hit a usage limit goes on | the kept continuation of that turn |
| Whether the message is finished | the conversation service, from the three above |

The person can allow continuations after a message has ended with a limit. That message
then goes on. A follow opened after that says so, and one that already told the end
doesn't take it back.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `EndedForGood` | When the end is told, no turn of the message runs, waits, is owed or is still to be continued. |
| `Tells` | The end is told at last, also after a restart. |

The model lets the gateway stop between any two steps, and lets a continuation be
planned, dropped, sent and saved while the reader is between its two reads. The negative
controls are in [turn-end.mjs](../../../../scripts/state-docs/probes/turn-end.mjs).
