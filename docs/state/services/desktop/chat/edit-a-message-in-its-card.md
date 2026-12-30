---
id: desktop-chat-edit-a-message-in-its-card
title: Edit a message in its card
kind: statechart
status: implemented
summary: An agent shows a message it wants to send. The person may change its
  words in the card before pressing a button. The press carries the words that
  were on the card, and the card shows them from then on in every window.
parent: desktop-chat
sources:
  - docs/state/tla/services/desktop/chat/MessageEdit.tla
  - design/features/agents/chat-views.md
  - src/conversation/model/message-edit.ts
  - src/conversation/application/message-edits.ts
  - src/conversation/ui/agent-view.tsx
  - crates/nessa-conversation/src/application/service/sending/views.rs
diagramLinks: {}
model:
  spec: tla/services/desktop/chat/MessageEdit.tla
  config: tla/services/desktop/chat/MessageEdit.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-30T17:09:02.741Z
  config: tla/services/desktop/chat/MessageEdit.cfg
  modelDigest: d299a80d460faafa323db1ef6947ea1909ebe421599aa8ca6ce166e8f8e8ecac
  states: 1272
  held:
    - TypeOK
    - SentIsWhatWasShown
    - TypingIsKept
    - SentWordsDoNotReturn
  broke: []
  unchecked: []
---
# Edit a message in its card

One chart follows the text of one message card in one window.

```mermaid
stateDiagram-v2
    [*] --> AsWritten: the card is drawn
    AsWritten --> Edited: the person types
    Edited --> Edited: types on, or the agent changes the message / keep the typing, say it changed
    Edited --> AsWritten: puts the agent's text back, or types it again
    AsWritten --> Sending: presses a button
    Edited --> Sending: presses a button / the card's words go with the press
    Sending --> Edited: refused, had typed / keep the typing, say why
    Sending --> AsWritten: refused, had not typed
    Sending --> AsWritten: its message is in the chat / the typing is over, the card shows what was sent
    Sending --> Edited: no answer / keep the typing until its message is in the chat
    AsWritten --> [*]: the card ends
    Edited --> [*]: the card ends
```

## Who owns what

| Fact | Owner |
| --- | --- |
| The message the agent wrote | the view, in the session journal |
| The words a press sent | the press, saved with the person's message |
| Which words stand on the card | read from the last press on this version of the message; nothing stores it a second time |
| What the person is typing | the window, by view, until it is sent. Another window does not see it |
| Whether a press is taken | the gateway, by the version of the view ([a view and its presses](../../gateway/agent-view.md)). The window reads it from the press's message in the chat |

## What travels

A press carries `words` only when the card showed something other than the
agent's message. The message's own text stays the button's answer, as for every
press. The agent reads both.

When a press's turn ends without a change by the agent, the card opens again
with the words that were sent. When the agent changes the message, its new text
stands and the sent words are history.

A press is refused when the agent changed the card on the way. So words typed
over an older message are never sent as if they were typed over the new one:
the card first shows that the message changed, and the person presses again.

The window forgets the typing when the press's message is in the chat. That is
what says the gateway took it, also when the answer to the press was lost and
when the message is sent again later. The next view may already hold the agent's
following message, and the old words must not lie over it. Until the card's next
state arrives, the card goes on showing what was sent.

While the message is not in the chat, the typing stays. Typing on after a press
starts new words, which that press's message does not end.

An ended card keeps the words that were sent, unless the agent wrote a new
message after them.

## Rules the model checks

| Rule | Meaning |
| --- | --- |
| `TypeOK` | Every variable stays in its declared domain. |
| `SentIsWhatWasShown` | The words the gateway holds for an accepted press are the ones the card showed, also after the card opens again. |
| `TypingIsKept` | Typing stays until it is sent, taken back, or the card ends. |
| `SentWordsDoNotReturn` | Words that were sent never come back as unsent typing. |

The model has one window, another window that may answer first, one change by
the agent or one opening again, answers that are lost, and any order of arrival. It leaves out how the
text field works and the limits on the text; tests hold those. A test walks every
order of the same events through the window's own code.
