---
id: gateway-webhook-hand-over
title: Taking webhooks from Nessa Cloud
kind: statechart
status: implemented
parent: gateway
summary: A gateway takes what waits in its inbox at Nessa Cloud, starts a turn
  or sets the webhook aside, saves how far it is, and only then confirms.
sources:
  - crates/nessa-gateway-cloud/src/nessa_cloud/webhooks/application/service.rs
  - crates/nessa-gateway-cloud/src/nessa_cloud/webhooks/application/round.rs
  - crates/nessa-gateway-cloud/src/nessa_cloud/webhooks/domain/state.rs
  - crates/nessa-gateway-cloud/src/nessa_cloud/webhooks/domain/place.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/WebhookHandOver.tla
  config: tla/services/gateway/WebhookHandOver.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-23T11:57:07.591Z
  config: tla/services/gateway/WebhookHandOver.cfg
  modelDigest: f46a2c8d0f0f511afb8f27cc8d8115a4103c98e38b8daabdffd28318756e48a3
  states: 1143
  held:
    - TypeOK
    - NothingGoesMissing
    - ThePlaceIsTrue
    - OneTurnEach
  broke: []
  unchecked: []
---
# Taking webhooks from Nessa Cloud

Nessa Cloud keeps webhooks for a computer that may be off, each one locked for it,
as the [inbox contract](https://github.com/nessalabs/nessa-pages/blob/build/nessa-cloud/contract/inbox/inbox.md)
says. This page follows how the gateway takes them.

## One round

```mermaid
stateDiagram-v2
    [*] --> Resting
    Resting --> Asking: started, rung, or a few minutes passed
    Asking --> Asking: another inbox, save it with order 0
    Asking --> Telling: some were given up on
    Asking --> Handling: some wait
    Asking --> Resting: nothing waits, or no answer
    Telling --> Handling: told and saved
    Handling --> Saving: a turn started, or set aside
    Handling --> Resting: can't be done now, try later
    Saving --> Handling: more in this answer
    Saving --> Asking: that was the last one, confirm
```

The gateway keeps one fact: its place, which is the inbox and the last order it is
done with. It is saved in the same write as what was set aside and what the person
is told is missing.

It can stop at any point. It then asks again from its place, and the webhook it was
at comes once more. [Starting a webhook's turn](webhook-turn.md) follows why that
starts no second turn and doesn't hold back the webhooks after it.

The same socket says when an invitation changed. The gateway hands that on to
[hand-offs](../../../../design/features/agents/handover.md) and keeps the socket open for
it also without an address. Nothing of a round depends on it.

A vault that was put back from an older copy holds a place that is too far back. The
service then has a gap between that place and what it still keeps. The person is told
about those webhooks as missing too, and the gateway goes on after them. An answer
that is wrong in itself, with a gap or a repeat inside it, is refused and asked for
again.

A webhook that can't be opened or used is set aside with the reason. Otherwise it
would hold back every later one.

## Who owns what

| Fact | Owner |
|---|---|
| What waits, its order, what was given up on | Nessa Cloud |
| How far this gateway is | The gateway's place, in the vault |
| Whether a webhook already started a turn | The chat's own record of commands, see [the turn](webhook-turn.md) |
| Whether the sign-in still counts | The sign-in's owner. An ended one stops the round |

## Rules the model checks

Two inboxes, two webhooks in the first, a stop between any two steps, confirmations
that arrive late or never, and webhooks that get too old at any time.

| Rule | Meaning |
|---|---|
| `NothingGoesMissing` | A webhook the service kept still waits, was dealt with, or was given up on because of its age. |
| `ThePlaceIsTrue` | The place passes only webhooks that were dealt with, or that the person was told are missing. |
| `OneTurnEach` | One webhook starts one turn, however often it is handed over. |

Each control in
[webhook-hand-over.mjs](../../../../scripts/state-docs/probes/webhook-hand-over.mjs)
takes one step away and breaks a rule.

## Left out

- What still waited when the computer signed out, or signed in again. The service
  removes it on purpose (INBOX-006), and the person isn't told. `NothingGoesMissing`
  speaks of the inbox the computer has now.
- How a turn starts. Here that is one step that happens or doesn't.
- How long the gateway waits before it asks again.
