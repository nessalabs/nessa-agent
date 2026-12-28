---
id: desktop-workspace-decision-answer-hold
title: Hold an answer before it leaves
kind: statechart
status: implemented
parent: desktop-workspace
sourceRevision: "ed7802319af2586591075deb91658836c34dfdf0"
summary: An answer picked on the decision pill waits a few seconds with Undo
  before it is sent. Undo sends nothing, only one answer is held at a time, and
  a held answer is released only while the window's list still asks that exact
  ask, so an ask replaced during the hold is never answered with words meant for
  the one before. A note typed after a pick, and a Rethink, are held the same
  way and only for the ask they were typed for.
sources:
  - docs/state/tla/services/desktop/workspace/DecisionAnswerHold.tla
  - src/desktop/workspace/model/decisions-viewer.ts
  - src/desktop/workspace/model/decisions-viewer.test.ts
  - src/desktop/workspace/ui/decisions/decision-answers.tsx
  - src/desktop/workspace/ui/decisions/decision-pill.tsx
  - src/desktop/workspace/ui/decisions/decisions-view.test.tsx
  - verification/eval/desktop/stories/decision-pill.ts
  - verification/eval/desktop/stories/decision-rethink.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/DecisionAnswerHold.tla
  config: tla/services/desktop/workspace/DecisionAnswerHold.cfg
modelCheck:
  sourceRevision: "ed7802319af2586591075deb91658836c34dfdf0"
  checker: tlc-1.7.4
  date: 2026-12-19T08:00:35.663Z
  config: tla/services/desktop/workspace/DecisionAnswerHold.cfg
  modelDigest: 7055dbfd9e8b45f49dff10ea8d65696a55e924c6515a68f738224b351fb4478a
  states: 544
  held:
    - TypeOK
    - NoSendAfterUndo
    - NoStaleRelease
    - AnsweredOwnAsk
    - AnsweredOnce
    - OneFlight
    - NoteGoesToItsAsk
  broke: []
  unchecked: []
---
# Hold an answer before it leaves

Go on the decision pill, or Enter, does not send at once. The answer is held
for four seconds while the pill shows it with Undo. Undo puts the pill back as
it was, with the pick kept. When the hold ends, or when the person closes the
page, the answer is released: it goes through the viewer's ordinary send,
which admits it only when the window's list still asks that ask in that chat
and nothing else is going to it.

## Who owns what

| Fact | Owner |
| --- | --- |
| Whether an ask still waits | the gateway; the window's list follows it |
| A note or Rethink being typed | `ViewerState.drafts`, keyed by the ask it was typed for |
| The held answer: which chat, which ask, which words, and whether it sends the ask back | `ViewerState.held`, changed only by `hold`, `unhold` and `release` in `decisions-viewer.ts` |
| When the hold ends | the one timer in `DecisionAnswersProvider`, started on `hold` and cleared on `unhold`, `release` and unmount |
| What is going to each chat | `ViewerState.flights`, as before ([Needs you viewer](needs-you-viewer.md)) |
| Whether the answer lands on the ask it was meant for | the gateway, by the message's `ifAskId` |

## One answer

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Noting: letter (pick kept, note field open for this ask)
    Noting --> Idle: Esc (pick and note kept)
    Noting --> Held: Enter (label, or label and note)
    Idle --> PickingFolder: letter or Go on a choice that picks a folder
    PickingFolder --> Idle: Esc or Cancel (nothing picked)
    PickingFolder --> Noting: Choose (path and computer in the note field)
    Idle --> Rethinking: R or Not true (the assumption quoted)
    Rethinking --> Idle: Esc (dropped)
    Rethinking --> Held: Send [some words] (held as a return)
    Idle --> Held: Go (list asks it, nothing held, nothing going to the chat)
    Held --> Idle: Undo (timer cleared, pick kept)
    Held --> Sending: hold ends or page closes, list still asks it
    Held --> Idle: hold ends or page closes, list no longer asks it (not sent, "no longer asked")
    Sending --> Idle: settled
```

A choice whose `picks` is `folder` is never held by its label alone. Its
folder window opens over Decisions, and what is chosen there becomes the note,
which the person reads and sends like any other. Where the window has no
folders to show, the note field opens at once and takes the path as words.

## Model

`DecisionAnswerHold.tla` lets the gateway ask up to two asks in turn, take an
ask down, and the window's list catch up late. The person holds up to two
answers. Its rules:

- **NoSendAfterUndo**: an answer the person undid is never released.
- **NoStaleRelease**: an answer is released only while the list still names the
  ask it was held for.
- **AnsweredOwnAsk**: the gateway counts an answer only for the ask it names.
- **AnsweredOnce**: each ask is answered at most once.
- **OneFlight**: at most one answer is going at a time.
- **NoteGoesToItsAsk**: a held note names the ask it was typed for, even when
  the list moved to another ask while it was typed.

The negative controls in
[decision-answer-hold.mjs](../../../../../scripts/state-docs/probes/decision-answer-hold.mjs)
release without the list check, leave the timer running after Undo, let
the gateway take an answer for any waiting ask, and hold a note for the ask
now on screen instead of the one it was typed for; each breaks the rule it
names.
`decisions-viewer.test.ts` drives `hold`, `unhold` and `release` through the
same orders, and the eval story `decision-pill` replaces an ask during a hold
on the mock agent and checks nothing is sent to the new one. The eval story
`decision-rethink` sends an ask back from Not true and answers the next with a
pick and a note.

## Model coverage

Disposition: direct model.

Bounds: two asks (three, with notes, passes 5,000 states, over the probe
runner's limit), and a note is typed only before the first hold, so a note
after an Undo is not modelled; the viewer tests cover that order.

Excluded: the folder window, which only writes a note for the ask it was opened
on, the hold's length (any length keeps the rules), the page's drawing,
and question pages, whose answer goes when the last page is decided, as the
[Needs you viewer](needs-you-viewer.md) says.

A model result establishes bounded design safety only.
