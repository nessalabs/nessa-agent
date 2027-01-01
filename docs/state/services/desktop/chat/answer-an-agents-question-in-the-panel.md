---
id: desktop-chat-answer-an-agents-question-in-the-panel
title: Answer an agent's question in the panel
kind: statechart
status: implemented
summary: An agent's own question sits on top of the panel's message box, one card
  at a time. Presses and typed words fill the cards, Enter goes on, and the whole
  answer is sent once.
parent: desktop-chat
sources:
  - src/conversation/model/question-deck.ts
  - src/conversation/model/questions.ts
  - src/conversation/model/option-letter.ts
  - src/conversation/ui/use-question-asks.ts
  - src/conversation/ui/ask-card.tsx
  - src/conversation/application/queries/waits-for-answer.ts
  - src/conversation/adapters/store/slice.ts
  - src/conversation/model/answered-ask.ts
  - src/conversation/ui/answered-card.tsx
  - crates/nessa-projection/src/questions.rs
  - src/conversation/model/owner-question.ts
  - src/conversation/model/message-answer.ts
  - src/conversation/ui/transcript.tsx
  - src/panel/ui/owner-ask.tsx
  - src/panel/ui/use-composer.ts
  - src/panel/ui/app.tsx
sourceRevision: "84eba98f07a8e9132685543dfec59d7597648538"
diagramLinks: {}
---
# Answer an agent's question in the panel

An agent can ask up to sixteen questions at once. The panel shows one card on the
message box and tucks the rest behind it. It takes the same place as
[a permission question](answer-a-permission-question-in-the-panel.md), after it.

## Who owns what

| Fact | Owner | How others learn it |
| --- | --- | --- |
| Which questions wait, and what became of each | the gateway | the conversation view the panel follows |
| Which card is in front, what each holds, and when the whole is answered | `deckAfter` in `question-deck.ts` | `AskCard` draws it |
| Which picks a question needs | `questions.ts` | the deck asks it before it calls a card done |
| Which question set is in front, and that its card was drawn long enough | `QuestionDesk`, held by `useQuestionAsks` | the buttons rest until then |
| Which letter an option has, and what a letter alone names | `option-letter.ts` | the card draws it, and a letter pressed or typed is a pick |
| Whether typed words are an answer or a message | `say` in `useQuestionAsks` | the message box asks before it sends |
| Which answers are on their way or taken | `useQuestionAsks`, by question | a card that was answered takes nothing more while it is still listed |
| What was answered, once it is over | `ExecutionUpdate::QuestionAnswered` in the chat's record | the projection adds one question notice to the turn, and `AnsweredCard` draws it with every option |
| That something waits for the person | `waitsForAnswer` | the chat, its tab, and Ask again |

```mermaid
stateDiagram-v2
    [*] --> None
    None --> Loading: listed, not read yet
    Loading --> Drawn: read
    None --> Drawn: view lists a question
    Drawn --> Open: drawn for half a second
    Open --> Drawn: another card comes to the front, or window or tab hidden
    Open --> Open: pick, words, skip or move, cards still open
    Open --> Done: every card is settled
    Done --> Open: a pick is taken back
    Done --> Sending: Send or Enter, or the press itself when there is one card
    Open --> Sending: a required question is skipped / declines the whole
    Sending --> None: taken, or ended elsewhere / unsent words go back to the box
    Sending --> Done: refused / the reason is shown, the cards keep what they hold
    Open --> None: ended elsewhere / unsent words go back to the box
```

Every order of presses, words, skips and moves is explored on the real reducer in
`question-deck.test.ts`. The half second, the chat that is not in view and words
that come back are tested in `ask-card.test.tsx`.

An answer, or a whole ask turned down, stays in the chat as a card with the
question and what was picked; pressing the question shows every option. It comes from the record, so it is there
after a restart and on every device. An ask that ended without an answer leaves
nothing behind.

Everyone who may read the chat sees it, like the person's own messages. Only the one
who was asked is offered the question while it waits. A chat that shows only what its
agent posts keeps the card too. On another machine, where nobody can answer, Nessa
turns the question down itself, and the chat there says it was skipped.

## A decision on the same card

A decision an agent asks for (`ask_owner`) is drawn on this card too, when no question
of the agent's own waits. It is not a question of the turn: the answer is a message, and
the gateway settles the decision with it.

| Fact | Owner | How others learn it |
| --- | --- | --- |
| Which decision waits, and what a message answered | the gateway, with the chat's decisions | the chat's row, and `answered` on the message |
| What became of a choice pressed here | `useOwnerQuestion`, by decision | the card rests, or says the choice was not sent and offers every option again |
| What a message just sent is expected to answer | `expectedAnswer` in `message-answer.ts`, asked once as the message starts, and only where it is sure | the row is a card at once, until the view says what was answered; an unsure one stays a message until then |

The chat draws a message that answered as the same folded card, in place of the
message. One with a file or a quote, or with words too long for a card, stays a message.
