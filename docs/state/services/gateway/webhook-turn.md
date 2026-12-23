---
id: gateway-webhook-turn
title: Starting a webhook's turn
kind: statechart
status: proposed
parent: gateway
summary: A webhook starts at most one turn, in the chat that was saved for it
  first, and never holds back the webhooks after it.
sources:
  - crates/nessa-gateway/src/nessa_cloud/webhooks/application/service.rs
  - crates/nessa-gateway/src/nessa_cloud/webhooks/infrastructure/admitter.rs
  - crates/nessa-sdk/src/application/agent_execution/commands/mutation.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/WebhookTurn.tla
  config: tla/services/gateway/WebhookTurn.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-23T11:56:50.651Z
  config: tla/services/gateway/WebhookTurn.cfg
  modelDigest: 0f16c9e2ca440fe727d11f825028649ada4ba645c80d907bb1998141cfcd5cd9
  states: 184
  held:
    - TypeOK
    - OneTurnInOneChat
    - StartedIsTrue
    - AlwaysAWayOn
  broke: []
  unchecked: []
---
# Starting a webhook's turn

A webhook goes to the chat that works on its issue. When there is none, or it can't
take a message, it goes to the chat its address was made in. This page follows one
webhook from there. [Taking webhooks from Nessa Cloud](webhook-hand-over.md) follows
the round around it.

It is the plan for the new inbox. Today's gateway looks the chat up again each time
and tries once more after a stop, so a webhook can start turns in two chats, and one
that stopped while its turn started holds back every later one.

## One webhook

```mermaid
stateDiagram-v2
    [*] --> Picked: save the chat for it
    Picked --> Attempted: the chat records the attempt
    Attempted --> Started: the turn began, and that is recorded
    Attempted --> Attempted: a stop, or no answer
    Started --> [*]: saved as started
    Attempted --> SetAside: tried again, and nobody can say whether it began
    Picked --> SetAside: the chat is gone
    SetAside --> [*]: the person sees it, with its chat
```

The chat is saved before the first try. Every later try goes to that one, whatever
the issue's chat is by then. A chat that refuses isn't followed by another one: its
refusal is the same whether or not the turn had begun.

The chat's record of commands says "attempted" before a turn starts and "settled"
after it. A webhook found at "attempted" may have started its turn or not. It isn't
sent again. It is set aside, says so, and names the chat, where the person can look.

## Which webhook is the same one

The turn is found by the sender's own event id, or by Nessa Cloud's id for the
webhook when the sender gives none. So a sender that repeats an event starts no
second turn in that chat. A different message with an event id that was used before
is set aside.

## Rules the model checks

One webhook, two chats that can close, an issue whose chat changes at any time, and a
stop at any step.

| Rule | Meaning |
|---|---|
| `OneTurnInOneChat` | One webhook starts at most one turn, in one chat. |
| `StartedIsTrue` | A webhook saved as started did start its turn. |
| `AlwaysAWayOn` | A webhook that is tried again always has a next step, so the later ones aren't held back for good. |

Each control in
[webhook-turn.mjs](../../../../scripts/state-docs/probes/webhook-turn.mjs)
takes one step away and breaks a rule.

## Left out

- A sender that repeats an event after the issue moved to another chat. That is a
  webhook of its own, and it can start a turn there.
- Waiting for a chat that can't take a message for a moment. That holds the round.
