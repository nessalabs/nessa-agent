---
id: gateway-card-text
title: Send the text on a message card once
kind: statechart
status: implemented
parent: gateway
summary: A person sends the text an agent wrote on a card. One record says
  whether that text is going, out, not out or unknown. Every other button and
  every change by the agent asks that record, so a text goes out once at most
  and the agent hears what really happened.
sources:
  - docs/state/tla/services/gateway/CardText.tla
  - design/features/agents/chat-views.md
  - design/features/gateway/text-messages.md
  - crates/nessa-conversation/src/application/service/sending/views.rs
  - crates/nessa-gateway-messages/src/cards.rs
  - crates/nessa-gateway-messages/src/sending.rs
  - crates/nessa-messages/src/sending.rs
  - crates/nessa-messages-store/src/lib.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/CardText.tla
  config: tla/services/gateway/CardText.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-31T12:15:40.970Z
  config: tla/services/gateway/CardText.cfg
  modelDigest: 8ff7e0fdbbe645bc554b5277784a8a0d54ce7a31ae2ace65ac9eede4273a2e25
  states: 36
  held:
    - TypeOK
    - TextGoesOutOnce
    - AgentHearsWhatHappened
    - NoWriteOverASentText
    - ASentTextCanBeTold
    - GoingNeverSticks
  broke: []
  unchecked: []
---
# Send the text on a message card once

One chart follows the text of one card. The record belongs to what the agent
last wrote on the card, so a change by the agent starts a new one.

```mermaid
stateDiagram-v2
    [*] --> NotOut: agent writes the card
    NotOut --> Going: person presses Send / written down first
    Going --> Out: Messages took it
    Going --> NotOut: it surely did not go out
    Going --> Unknown: nobody can say, or the gateway stopped
    NotOut --> NotOut: another button / the agent hears it
    Unknown --> Unknown: another button / the agent hears it
    Out --> Told: the button that sends / the agent hears "sent"
    NotOut --> [*]: agent changes or ends the card
    Unknown --> [*]: agent changes or ends the card
    Told --> [*]: agent changes or ends the card
```

## Who owns what

- **Whether the text went out**: the record in `nessa-messages-store`, and
  nothing else. The window's own copy only draws the card.
- **The number and the card's version**: the session journal. The window names
  the card and the words, never the number.
- **What the agent hears**: the chat's queue, as for any press. See
  [the view itself](agent-view.md).

## Events

| Event | Checked | Outcome |
| --- | --- | --- |
| Send | who may send in this chat, the card's version, the words, and the record | Written down as going, then handed to Messages. A text that is out or unknown is never handed over again |
| Any other button | the record | Taken while the text is not out or unknown. Refused as changed while it is going or once it is out |
| The button that sends, as an answer to the agent | the record and the words | Taken only once these words are out |
| Change or end by the agent | the record | Refused while the text is going, and while it is out and the agent has not heard |
| The gateway starts | the record | A text still going is unknown from then on |

A text begins, a press is taken and an agent's change is saved under one lock for
the card, so none of them decides on what another is just changing. The record
keeps the words, so a window that lost its press still tells the agent the ones
that went out. Whether a text is still going is known only to the running
server. A text without an end that no send is working on is unknown, after a
restart and when its end couldn't be written down.

## Rules the model checks

| Rule | Meaning |
| --- | --- |
| `TypeOK` | Every variable stays in its declared domain. |
| `TextGoesOutOnce` | A text that is out, or may be, never begins again. |
| `AgentHearsWhatHappened` | The agent is told "sent" only when the text is out, and hears no other button while it is going or once it is out. |
| `NoWriteOverASentText` | The agent never changes or ends a card whose text is going, or out and not yet told. |
| `ASentTextCanBeTold` | Once a text is out, the button that sends can always tell the agent, from any window. |
| `GoingNeverSticks` | A text on its way always ends. |

The model has one card with up to three versions by the agent. It leaves out who
may press and how Messages is asked. The negative controls are in
[card-text.mjs](../../../../scripts/state-docs/probes/card-text.mjs).
