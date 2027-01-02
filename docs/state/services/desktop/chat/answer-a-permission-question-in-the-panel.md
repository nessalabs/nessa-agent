---
id: desktop-chat-answer-a-permission-question-in-the-panel
title: Answer a permission question in the panel
kind: statechart
status: implemented
summary: A permission question sits on top of the panel's message box, one at a
  time. A press counts once the question has been drawn for half a second, and
  words sent meanwhile leave every question waiting.
parent: desktop-chat
sources:
  - src/conversation/model/panel-asks.ts
  - src/conversation/model/asked-tool.ts
  - src/conversation/model/permission-words.ts
  - src/conversation/model/permission-choices.ts
  - src/conversation/ui/use-permission-asks.ts
  - src/conversation/ui/use-settling.ts
  - src/conversation/ui/permission-question.tsx
  - src/conversation/ui/access-question.tsx
  - src/conversation/model/skipped-ask.ts
  - src/conversation/ui/skipped-question.tsx
  - src/conversation/adapters/store/ask-again.ts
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
  date: 2027-01-01T22:46:03.955Z
  config: tla/services/desktop/chat/PanelPermissionQuestion.cfg
  modelDigest: be3dcfdb51f9eff177cbe0c3d9bc07f773ae56681f70815c69e8c67ddb67580e
  states: 1982
  held:
    - TypeOK
    - FrontWaits
    - SettledWasShown
    - AllowedWasShown
    - WordsAfterAnswers
    - QuestionsKeepWaiting
    - NothingAllowedAfterWords
    - WordsKept
    - Witness
  broke: []
  unchecked: []
---
# Answer a permission question in the panel

When an agent needs a yes, the panel asks one short question on top of the
message box, with **Not now** and **Allow**. The rest is behind Details and the
arrow beside Allow. Typing a message is not an answer: the
question keeps waiting, and the gateway gives the agent the message once the running
answer has ended, as in the window.

## Who owns what

| Fact | Owner | How others learn it |
| --- | --- | --- |
| Which reviews wait, and what became of each | the gateway | the conversation view the panel follows |
| Which waiting question is in front, whether it has been drawn long enough, and what an open "Allow all" covers | `AskDesk` in `panel-asks.ts`, held by `usePermissionAsks` | `PermissionQuestion` draws it |
| What a send does to waiting questions | nothing does: `sendDraft` sends the words and no answer | only a press answers, however the words were sent |
| Which server and tool ask | `askedTool` in `asked-tool.ts` | the sentence, the choices and the Details |
| What the question says | `askWords` in `permission-words.ts` | one sentence, a detail, a command, and every argument and the tool's name under Details |
| Which choices are offered | `askChoices` in `permission-choices.ts` | Allow, Not now, and lasting choices only where their label says what they cover |
| That an answer is on its way | one line of turns per chat in `control-turns.ts`, shown as `controlPending` | the buttons wait; a send stops the turn before its next answer and waits for its end |
| What a question nobody answered was about | the gateway, as `skipped` on the deadline's notice | one line in the chat; Ask again names the turn in `reviews.retry`, and the gateway tells the agent what was missed in an input of Nessa's own, once per turn, which the chat shows as no message |
| The typed words | the draft, then the turn `sendDraft` makes | a refused send puts them back in the draft |

```mermaid
stateDiagram-v2
    [*] --> None
    None --> Drawn: view lists a question
    Drawn --> Ready: drawn for half a second
    Ready --> Drawn: window or tab hidden
    Drawn --> Drawn: press / nothing
    Ready --> Answering: Allow, Not now or Allow all
    Ready --> Ready: words sent / the question stays
    Drawn --> Drawn: words sent / the question stays
    Answering --> Drawn: answered, another waits
    Answering --> None: answered, none waits
    Answering --> Answering: words sent / no further question is allowed, the rest stay
    Answering --> Ready: refused / the reason is shown
```

## Rules (checked by PanelPermissionQuestion)

| Rule | Invariant |
| --- | --- |
| The question in front is one that waits | `FrontWaits` |
| A question is only ready once it was drawn long enough, and a new one never takes the place of the one being read | `SettledWasShown` |
| Nothing is allowed that was not in front or named in the open "Allow all" list | `AllowedWasShown` |
| Words go to the agent only after an answer already on its way has ended | `WordsAfterAnswers` |
| Words close no question | `QuestionsKeepWaiting` |
| An "Allow all" allows nothing more once the person sent words | `NothingAllowedAfterWords` |
| Words are never lost | `WordsKept` |

Bounds: two reviews, one message, one command at a time (the
chat's control turn). An answer that words overtake may still end as allowed or closed;
the words wait for it. Reviews are checked up to symmetry. A question
that is still loading is one the panel has not listed yet, and it asks afterwards. A refusal, an expiry and
another window's answer all count as closed. The half second itself and the
hidden window are tested in `permission-question.test.tsx`; every order of three
questions is explored on the real reducer in `panel-asks.test.ts`. Two or three messages
behind one held answer are tested on the real store in `words-and-questions.test.ts`. Probes:
`scripts/state-docs/probes/panel-permission-question.mjs`, seven controls that
each break their rule, and two witnesses.
