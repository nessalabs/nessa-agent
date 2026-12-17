---
id: desktop-workspace-decision-reads
title: Read a chat's decisions once for every place that shows them
kind: statechart
status: implemented
parent: desktop-workspace
summary: One shared reader asks the chat's gateway for its decisions. Reads can
  answer in any order and can fail. The list shown is the answer of the newest
  read that succeeded, the state says how the newest read asked stands, and each
  caller of read-now gets its own read's answer, so a failed dialog refresh
  never hides a confirmation an earlier read found.
sources:
  - docs/state/tla/services/desktop/workspace/DecisionReads.tla
  - src/desktop/workspace/model/decision-reads.ts
  - src/desktop/workspace/model/decision-reads.test.ts
  - src/desktop/workspace/ui/chrome/decisions-source.tsx
  - src/desktop/workspace/ui/decisions/decision-answers.tsx
  - src/desktop/workspace/ui/decisions/decisions-view.test.tsx
  - verification/eval/desktop/stories/decision-confirmation-reads.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/DecisionReads.tla
  config: tla/services/desktop/workspace/DecisionReads.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-17T01:09:20.598Z
  config: tla/services/desktop/workspace/DecisionReads.cfg
  modelDigest: d37bf966463957c77780ed83874869a8cb786f4e0de4024dd526fae6b86c3975
  states: 121
  held:
    - TypeOK
    - ShowsNewestAnswered
    - StateIsNewestAsked
    - CallerGetsOwnAnswer
  broke: []
  unchecked: []
---
# Read a chat's decisions once for every place that shows them

Chat context, the chat's decisions dialog, the transcript card's auto-pick
line and the answer confirmation all read a chat's decisions through one
reader per window (`DecisionReads` in `decisions-source.tsx`). A chat is read
when the first of them appears, when its ask changes, on retry, when the
person's decision settings change, and when an answer needs confirming.

## Who owns what

| Fact | Owner |
| --- | --- |
| A chat's decisions and their outcomes | the chat's gateway, through `DecisionSource.decisions` |
| The order of reads | the reader's read counter, one number per read asked |
| The list shown and its state | `HeldDecisions` per chat, changed only by `readAsked`, `readAnswered` and `readFailed` in `decision-reads.ts` |
| Whether a sent answer was recorded | the confirmation's own read, which `readNow` returns to its caller |

## One chat's reads

```mermaid
stateDiagram-v2
    [*] --> Reading: read asked
    Reading --> Read: newest read answers
    Reading --> Reading: older read answers, newer than the list shown (list replaced)
    Reading --> Reading: older read answers or fails, otherwise (dropped)
    Reading --> Failed: newest read fails (list kept)
    Read --> Reading: read asked (list kept)
    Failed --> Reading: read asked (list kept)
    Failed --> Failed: older read answers, newer than the list shown (list replaced)
    Failed --> Failed: older read answers or fails, otherwise (dropped)
```

A read that answers replaces the list when no later-asked read has already
answered. A read that fails changes only the state, and only when it is the
newest read asked. So when a confirmation read is overtaken by a dialog
refresh that then fails, the confirmation's list still shows, in either order
of completion.

## Model

`DecisionReads.tla` asks up to four reads of one chat and lets each answer or
fail in any order. Its rules:

- **ShowsNewestAnswered**: the list shown is the answer of the newest-asked
  read that has answered, or none.
- **StateIsNewestAsked**: the state is the newest asked read's: reading while
  it is out, read once it answered, failed once it failed.
- **CallerGetsOwnAnswer**: every caller gets its own read's answer, whatever
  the shared list shows.

The negative controls in
[decision-reads.mjs](../../../../../scripts/state-docs/probes/decision-reads.mjs)
let only the newest read show its answer (the rule this page replaced), let an
older failure mark the state failed, and give an overtaken caller nothing.
`decision-reads.test.ts` replays every order of up to four reads against the
real transition functions, and the `answer-delivery` cases in
`decisions-view.test.tsx` hold a confirmation read, start a dialog refresh,
finish them in both orders with the refresh failing, and check one confirmed
answer, the answer still shown, and no second send. The eval story
`decision-confirmation-reads` plays the same race in a Chromium window on a
real gateway: it loses the answer's acknowledgement, holds the read that finds
the answer, fails every read asked after it in both completion orders, and
waits for the dialog to show the answer decided beside the failed refresh,
with one answer sent.

## Model coverage

Disposition: direct model.

Excluded: which gateway answers (the source is given per chat), the dialog's
drawing, and the answer flight and hold, which the
[Needs you viewer](needs-you-viewer.md) owns.

A model result establishes bounded design safety only.
