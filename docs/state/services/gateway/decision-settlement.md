---
id: gateway-decision-settlement
title: Settle an agent's ask
kind: statechart
status: implemented
parent: gateway
summary: Every way an agent's ask to its owner ends goes through one settle
  path, checked by one Cedar action, decision.settle. Normal asks start in
  screening until the person's decision helper surfaces, returns or answers them
  (each when the person turned it on, and an answer only with an easy choice) or
  the 20-second gateway deadline surfaces them; access asks and rule questions
  bypass screening. A change to a decided ask never settles a newer one.
  Settling is two steps under the chat's summary lock (bind, then confirm or
  take back), and confirmed outcomes trigger learn-<askId> once, submitted under
  a stable id and closed only after the helper accepted it.
sources:
  - crates/nessa-conversation-core/src/decision_helper.rs
  - crates/nessa-conversation/src/application/service/reviewing/settle.rs
  - crates/nessa-conversation/src/application/service/reviewing/auto_picks.rs
  - crates/nessa-conversation/src/application/service/sending/turn_origins.rs
  - crates/nessa-conversation/src/application/service/tools/agent_tools.rs
  - crates/nessa-conversation/src/application/service/sharing/shared_use.rs
  - crates/nessa-conversation/src/application/service.rs
  - crates/nessa-conversation/src/application/service/reviewing/answers.rs
  - crates/nessa-conversation/src/application/service/sending/submit.rs
  - crates/nessa-conversation/src/application/access_policy.rs
  - crates/nessa-conversation-stores/src/infrastructure/access_policy/cedar/ownership.cedar
  - crates/nessa-conversation-stores/src/infrastructure/access_policy/cedar/decisions.cedar
  - crates/nessa-conversation-stores/src/infrastructure/store.rs
  - crates/nessa-session-view/src/domain/conversation_summary.rs
  - crates/nessa-session-view/src/view.rs
  - design/features/agents/decision-settlement.md
  - design/features/agents/decision-helper.md
sourceRevision: "70831383453c5c2f25594bd2e0dbb9f3bb992f4e"
diagramLinks: {}
model:
  spec: tla/services/gateway/DecisionSettlement.tla
  config: tla/services/gateway/DecisionSettlement.cfg
modelCheck:
  sourceRevision: "70831383453c5c2f25594bd2e0dbb9f3bb992f4e"
  checker: tlc-1.7.4
  date: 2026-12-22T10:20:58.044Z
  config: tla/services/gateway/DecisionSettlement.cfg
  modelDigest: b393e0810049f744a31e83183b44fbba1ff36dbf8dbee7bb28d01220c29c85eb
  states: 905
  held:
    - TypeOK
    - OneConfirmedOutcome
    - OutcomeMatchesLog
    - OneWriterAtATime
    - OneLiveAsk
    - AutoPickOnlyWhenAllowed
    - ReturnedOnlyByPillOrHelper
    - HelperOnlyEasyChoices
    - FollowUpsSettleOnlyTheirAsk
    - LockNamesThePendingAsk
    - AccessNeverScreened
    - NobodyActsOnAnUnshownAsk
    - LearnsOnlyConfirmed
    - LearnsOnce
    - ClosedMeansLearned
    - ScreeningCanFinish
    - ConfirmedCanLearn
    - NeverStuckScreening
    - EveryDecisionLearned
  broke: []
  unchecked: []
---
# Settle an agent's ask

An agent asks its owner a question with `ask_owner`. When helper screening is
enabled for the person and project, normal decision asks start in `Screening`
(`shownAtMs` unset, `screening_deadline_ms = askedAtMs + 20_000`) while chat
shows the agent's question at once. Access asks and rule questions bypass
screening and enter `Waiting` immediately (`shownAtMs = askedAtMs`).

All writers that send an answer to the agent go through one settle path in the
conversation service behind one Cedar action, `decision.settle`: a message the
person types in chat (allowed even while screening), an answer from the
decision page (the pill, only once shown), a voice call answer (only once
shown), auto-pick (only once shown and due from `shownAtMs`), or the decision
helper (only while screening: `returned` when returning is turned on, `decided`
when the person chose to let it answer easy choices).

```mermaid
stateDiagram-v2
    [*] --> Screening: ask_owner [screenable and helper on] / shownAtMs unset, 20s deadline saved
    [*] --> Waiting: ask_owner [access, rule question, or helper off] / shownAtMs = askedAtMs
    Screening --> Waiting: decision_screen(surface) or 20s deadline / shownAtMs = now
    Screening --> Pending: settle(chat) or settle(helper) [decision.settle allows] / answer bound, lock held
    Waiting --> Pending: settle(chat | pill | voice | auto-pick) [decision.settle allows] / answer bound, lock held
    Pending --> Decided: agent took answer [kind decided] / log row written, learn-<askId> once
    Pending --> Returned: agent took message [kind returned, pill or helper] / log row written, learn-<askId> once
    Pending --> Waiting: refused before delivery [shown] / answer left undelivered
    Pending --> Screening: refused before delivery [unshown] / answer left undelivered
    Pending --> Pending: gateway restarts / lock dropped, binding kept
    Pending --> Decided: repair reads saved turn [delivered, kind decided] / learn-<askId> once
    Pending --> Returned: repair reads saved turn [delivered, kind returned] / learn-<askId> once
    Pending --> Waiting: repair reads saved turn [not delivered, shown]
    Pending --> Screening: repair reads saved turn [not delivered, unshown]
    Screening --> Replaced: agent asks again
    Waiting --> Replaced: agent asks again
    Pending --> Replaced: agent asks again after restart
    Waiting --> Waiting: person pauses auto-pick
    Screening --> Withdrawn: person lost access to chat
    Waiting --> Withdrawn: person lost access to chat
    Decided --> [*]
    Returned --> [*]
    Replaced --> [*]
    Withdrawn --> [*]
```

- **Screening and 20-second deadline.** Normal asks enter `Screening` when the
  person's helper is enabled and healthy; `screening_deadline_ms` is persisted
  so a gateway restart cannot strand an ask. A surface verdict, the timeout,
  the helper being turned off, its turn ending without a verdict, or a failed
  dispatch sets `shownAtMs = now`, keeps which of these it was in
  `surface_cause`, and moves the ask to `Waiting`. An ask that ends
  or is shown any way but by the helper's own verdict, including one replaced
  or withdrawn, also stops the helper's turn. Access asks and rule questions never enter `Screening`.
- **Chat stays immediate; late verdicts drop.** Chat shows the agent's question
  right away, and a typed chat reply settles as `Decided by chat` even while
  `Screening`. Any late `decision_screen` verdict arriving after surfacing or
  settlement is dropped. Pill, voice, and auto-pick cannot act until `shownAtMs`
  is set, and auto-pick counts strictly from `shownAtMs`.
- **One path, one lock.** The settle path takes the chat's summary lock, asks
  `decision.settle`, binds the answer (`answer_attempt`), sends it to the agent,
  and confirms or takes it back under the lock.
- **The message keeps what it answered.** A message that decides an ask is saved
  with the ask's id, question, option labels and the option its text names, if it
  names one. The chat's view carries it as `answered`. A message that sends the ask
  back keeps nothing, and one sent again keeps what was saved the first time.
- **Sent back.** Either the person's pill Rethink or the decision helper (while
  screening, when `sendBack` is on in Cedar and the person still has drive
  standing) settles with kind `returned`.
- **Answered by the helper.** The helper may settle an ask as `decided` only
  while it is screening, only with a choice marked easy to undo that picks no
  folder, and only when the person's easy-choice level is `helper`. Cedar holds
  all three (`decision.helper_answer_only_easy`), and the reason it gave is part
  of the decision's text.
- **Change afterwards.** Change on a decided ask sends a chat message that names
  that ask (`followUpOf`). It is added to the changes on that decision and never
  settles anything, so a newer ask in the same chat keeps waiting. A
  message that ends before the agent reads it (removed, stopped, its share ended,
  its chat closed) drops that change, and a retried send does not bring it back.
  Cedar decides who may send one (`decision.follow_up_person_only`), and which
  decision the message names is saved before it is sent.
- **Learn once on confirm.** Only confirmed `Decided` and `Returned` outcomes
  owe `learn-<askId>` (never bind or take-back). A background loop submits the
  turn under that stable id and sets `learn_closed_at_ms` only after the helper
  accepted it, so a crash in between submits the same id again and still runs
  one turn. A failed send is retried for 24 hours. A turn the
  store kept but never confirmed cannot be sent under the same id again, so it is
  closed. When the helper is off for
  the person and project the row is closed without a turn. The model leaves out
  the helper being off and the 24-hour limit, and follows the learn turn of one
  ask, since each ask's turn is independent. `reason-<askId>` turns take the
  same loop.

## Rules the model checks

`EasyAsks` in the model are the asks whose choice is easy to undo and picks no
folder.

| Rule | Meaning |
|---|---|
| `OneConfirmedOutcome` | Each ask is confirmed at most once. |
| `OutcomeMatchesLog` | A decided or returned ask was confirmed once; a screening, waiting, replaced or withdrawn one never. |
| `OneWriterAtATime` | Never two answers bound at once. |
| `OneLiveAsk` | At most one ask is screening, waiting, or pending, and it is the newest. |
| `AutoPickOnlyWhenAllowed` | Auto-pick only settles a shown, easy recommended choice that picks no folder, whose wait is over and that the person has not paused. |
| `ReturnedOnlyByPillOrHelper` | An ask ends as returned only when the pill or the decision helper bound it. |
| `HelperOnlyEasyChoices` | The helper decides only an ask that was not shown yet, with a choice that is easy to undo and picks no folder, and never an access ask or rule question. |
| `FollowUpsSettleOnlyTheirAsk` | A change to an earlier decision never settles the ask that is waiting now. |
| `LockNamesThePendingAsk` | A held summary lock belongs to the one pending ask. |
| `AccessNeverScreened` | Direct asks (access asks and rule questions) never enter screening and are shown immediately. |
| `NobodyActsOnAnUnshownAsk` | Pill and auto-pick never settle an ask before it is shown. |
| `LearnsOnlyConfirmed` | `learn-<askId>` runs only after an outcome is confirmed (`decided` or `returned`), never on bind. |
| `LearnsOnce` | `learn-<askId>` runs at most once per ask. |
| `ClosedMeansLearned` | A learn turn is closed only after the helper accepted it. |
| `ScreeningCanFinish` | Every screening ask has the 20-second deadline timeout enabled. |
| `ConfirmedCanLearn` | Every confirmed ask that has not yet learned has `Learn` enabled. |
| `NeverStuckScreening` | Liveness: every screening ask eventually leaves screening. |
| `EveryDecisionLearned` | Liveness: every confirmed decided or returned ask eventually runs `learn` once and is closed. |

The negative controls are in
[decision-settlement.mjs](../../../../scripts/state-docs/probes/decision-settlement.mjs).
