---
id: desktop-chat-answer-a-permission-question-in-the-panel
title: Answer a permission question in the panel
kind: statechart
status: implemented
summary: A permission question sits on top of the panel's message box, one at a
  time. A press counts once the question has been drawn for half a second, and
  typed words turn every waiting question down before they are sent.
parent: desktop-chat
sources:
  - src/conversation/model/panel-asks.ts
  - src/conversation/model/asked-tool.ts
  - src/conversation/model/permission-words.ts
  - src/conversation/model/send-effect.ts
  - src/conversation/model/permission-choices.ts
  - src/conversation/ui/use-permission-asks.ts
  - src/conversation/ui/use-settling.ts
  - src/conversation/ui/permission-question.tsx
  - src/conversation/ui/access-question.tsx
  - src/conversation/model/skipped-ask.ts
  - src/conversation/ui/skipped-question.tsx
  - src/conversation/ui/question-dock.tsx
  - src/conversation/adapters/store/slice.ts
  - src/conversation/adapters/store/control-turns.ts
  - src/conversation/adapters/gateway/effects.ts
  - src/panel/ui/app.tsx
  - src/panel/ui/access-ask.tsx
diagramLinks: {}
model:
  spec: tla/services/desktop/chat/PanelPermissionQuestion.tla
  config: tla/services/desktop/chat/PanelPermissionQuestion.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-30T01:31:49.603Z
  config: tla/services/desktop/chat/PanelPermissionQuestion.cfg
  modelDigest: dc878c5b6d2cdb20edf2c2e5ab73412695eaf4ec336512c68859f34c0c42b68b
  states: 1790
  held:
    - TypeOK
    - FrontWaits
    - SettledWasShown
    - AllowedWasShown
    - WordsAfterAnswers
    - NothingAllowedAfterWords
    - WordsKept
    - Witness
  broke: []
  unchecked: []
---
# Answer a permission question in the panel

When an agent needs a yes, the panel asks one short question on top of the
message box, with **Not now** and **Allow**. The rest is behind Details and the
arrow beside Allow. Typing something else is also an answer.

## Who owns what

| Fact | Owner | How others learn it |
| --- | --- | --- |
| Which reviews wait, and what became of each | the gateway | the conversation view the panel follows |
| Which waiting question is in front, whether it has been drawn long enough, and what an open "Allow all" covers | `AskDesk` in `panel-asks.ts`, held by `usePermissionAsks` | `PermissionQuestion` draws it |
| What a send does to waiting questions | `sendEffect` in `send-effect.ts`, asked only by `sendDraft` | every way of sending (typing, Retry, Send again) turns down every loaded question; an answer to the agent's own question turns down none. Asking again after a lost reply is not a new send: it repeats the same message |
| Which server and tool ask | `askedTool` in `asked-tool.ts` | the sentence, the choices and the Details |
| What the question says | `askWords` in `permission-words.ts` | one sentence, a detail, a command, and every argument and the tool's name under Details |
| Which choices are offered | `askChoices` in `permission-choices.ts` | Allow, Not now, and lasting choices only where their label says what they cover |
| That an answer is on its way | one line of turns per chat in `control-turns.ts`, shown as `controlPending` | the buttons wait; a send stops the turn and waits for its end |
| What a question nobody answered was about | the gateway, as `skipped` on the deadline's notice | one line in the chat; Ask again sends the person's own message, so it takes the same way as typed words |
| The typed words | the draft, then the turn `sendDraft` makes | a refused send puts them back in the draft |

```mermaid
stateDiagram-v2
    [*] --> None
    None --> Drawn: view lists a question
    Drawn --> Ready: drawn for half a second
    Ready --> Drawn: window or tab hidden
    Drawn --> Drawn: press / nothing
    Ready --> Answering: Allow, Not now or Allow all
    Ready --> TurningDown: words sent
    Drawn --> TurningDown: words sent
    Answering --> Drawn: answered, another waits
    Answering --> None: answered, none waits
    Answering --> TurningDown: words sent / no further question is allowed
    Answering --> Ready: refused / the reason is shown
    TurningDown --> Sending: every question turned down or already settled
    TurningDown --> Ready: one could not be turned down / words back in the box
    Sending --> None: message accepted
```

## Rules (checked by PanelPermissionQuestion)

| Rule | Invariant |
| --- | --- |
| The question in front is one that waits | `FrontWaits` |
| A question is only ready once it was drawn long enough, and a new one never takes the place of the one being read | `SettledWasShown` |
| Nothing is allowed that was not in front or named in the open "Allow all" list | `AllowedWasShown` |
| Words go to the agent only after every question they answer has ended | `WordsAfterAnswers` |
| Nothing more is allowed once the person sent other words | `NothingAllowedAfterWords` |
| Words are never lost | `WordsKept` |

Bounds: two reviews, one message, one command at a time (the
chat's control turn). An answer that words overtake may still end as allowed or closed;
the words wait for it. The list of choices does not open or close while words wait. Reviews are checked up to symmetry. A question
that is still loading is one the panel has not listed yet: words do not turn it down, and
it asks afterwards. A refusal, an expiry and
another window's answer all count as closed. The half second itself and the
hidden window are tested in `permission-question.test.tsx`; every order of three
questions is explored on the real reducer in `panel-asks.test.ts`. Two or three messages
behind one held answer are tested on the real store in `turn-down.test.ts`. Probes:
`scripts/state-docs/probes/panel-permission-question.mjs`, nine controls that
each break their rule, and two witnesses.
