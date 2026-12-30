# Small views in the chat

## User intent

An agent can put a small live view in the chat: a timer, a message to approve,
or a small tool it made. The person reads it at a glance and presses a button
instead of typing. An agent uses a ready-made view when one fits and makes its
own when none does.

Sources:

- Issue: nessa-agent#3277.
- Agreed with Saurav on 2026-12-29 and 2026-12-30: the
  [mock](https://claude.ai/artifact/Cu8FnTsotWertUu35ApHXp) and the
  [plan](https://claude.ai/artifact/Udk77dQyxZnACCEPW5SsoK).
- State pages: [a view and its presses](../../../docs/state/services/gateway/agent-view.md)
  and [a timer](../../../docs/state/services/gateway/view-timer.md).

## Observations and assumptions

- A question with choices already has an owner, `ask_owner`
  ([settling an ask](decision-settlement.md)), and steps have one,
  `update_plan`. Both get a new look and no second record.
- A page the agent wrote already has an owner, the
  [artifact store](../gateway/artifact-store.md). A view names the artifact and
  its version and never holds the page.
- A view belongs to its chat. It is saved in the session journal, so an agent
  that resumes and a window that opens later see the same view.
- A press from any window reaches the same gateway. The window may be behind,
  so it says which version it showed.
- The gateway's alarms exist for workflows today. The timer uses that owner.

## Out of scope, decided

- A button in an agent's own view can only send its answer to the agent. It
  cannot run a tool or reach the network.
- A permission request is never drawn in a view.
- A press never interrupts a running turn.
- A timer that ends starts no agent turn.

## Requirements

- **CHATVIEW-001** [model]: A press counts only for the version of the view that the person had on screen, while it was open, and at most once per version.
  Model rules: gateway-agent-view#OnlyWhatWasOnScreen, gateway-agent-view#OnePressPerRevision, gateway-agent-view#OneAnswerPerPress
- **CHATVIEW-002** [model]: An accepted press gives the agent exactly one turn, also when the gateway stops right after taking it. A refused press gives none.
  Model rules: gateway-agent-view#TurnOnlyForAcceptedPress, gateway-agent-view#OwedTurnCanStart
- **CHATVIEW-003** [model]: An answered view opens again when the agent changes it or when the press's turn ends, so it never stays stuck, and an ended view stays ended.
  Model rules: gateway-agent-view#AnsweredNamesItsLiveTurn, gateway-agent-view#AnsweredCanOpenAgain, gateway-agent-view#EndedStaysEnded
- **CHATVIEW-004** [model]: Deleting the chat ends its views, its unsent presses and its timers.
  Model rules: gateway-agent-view#NothingRunsInADeletedChat, gateway-view-timer#DeletedChatHasNoTimer
- **CHATVIEW-005** [model]: A timer rings once and never early. One that ended while the gateway was off rings when the gateway is back.
  Model rules: gateway-view-timer#NeverRingsEarly, gateway-view-timer#RingsAtMostOnce, gateway-view-timer#AlarmIsForTheRunningTimer
- **CHATVIEW-006** [model]: Pause, Resume, Cancel and Undo act only on the timer the person saw. A stopped timer keeps its time left, and Undo works only for a short while.
  Model rules: gateway-view-timer#AppliedToWhatWasSeen, gateway-view-timer#StoppedTimerKeepsItsTime, gateway-view-timer#UndoOnlyInItsWindow, gateway-view-timer#RunsForItsWholeLength

## Plan

Each step adds its own rules here, with the checks that prove them, in the pull
request that builds it.

- [x] `late-answers` An answer pressed in the panel names its question ([DSET-011](decision-settlement.md#requirements)).
- [x] `models` This file, the two state pages and their models.
- [x] `components` One component set in Nessa UI, for our views and for agents' pages.
- [ ] `record` The view in the journal and on the wire, `show_view`, and the press.
- [ ] `drawing` Views in both windows, and the new look for plans and questions.
- [ ] `timer` The timer record, its alarm and its notice.
- [ ] `draft` The message draft.
- [ ] `own-pages` The agent's own pages in the panel.
- [ ] `keep` Keep, which gives a view its own dot in the panel.
- [ ] `more-views` PR checks, weather and flight, with shaders.

## Adversarial review

- An independent review of the first plan found that "pick one" and "steps"
  would have been second owners of a question and a plan. Both now use the
  existing owner.
- Writing the model showed that an answered view must open again under a new
  version. Under the same version, a second click held up on the way counts as
  a new answer.
- Pause at the exact end of a timer is refused, so a paused timer always has
  time left and the ring is never lost.
