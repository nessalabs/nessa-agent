# Feature: One way to settle an agent's ask

## User intent

When an agent asks its owner a question, exactly one thing ends it, and the
record says what: the person's typed reply, their answer from the decision
page, auto-pick after its wait, a newer ask, or the person losing the chat.
Later work (one voice session across the Decisions queue, a decision helper
that screens asks, project rules) adds writers to this same path instead of
writing beside it. People see no change in this phase.

Sources:

- Decisions v2 plan, approved by Saurav on 2026-12-19:
  claude.ai/artifact/6uJepYhuew6Z4R3Azhk8FE (phase 1).
- Mock: claude.ai/artifact/ESJ59NjkM6TWbqLpRaTJai.
- [Settle an agent's ask](../../../docs/state/services/gateway/decision-settlement.md):
  the statechart and its TLA+ model `DecisionSettlement`.
- Issue: nessa-agent#2380 (phase 1), nessa-agent#2387 (phase 2).

## Observations and assumptions

- The chat's summary owns whether an ask still waits; every change to it is
  written under the chat's summary lock (`summary_writes`).
- The person's send path already holds that lock from the check through the
  submission result, and records the bound answer as the decision row's
  `answer_attempt`; a restart is repaired from the saved turn
  (`recover_answer`).
- Auto-pick used to answer first on its own path and take the answer back
  when the send failed. It now sends through the person's path.
- An ask is shown when it is kept until a decision helper screens asks
  (phase 5), so `shownAtMs` equals `askedAtMs` here.
- Alpha: stored decision rows are reset, not migrated.

## Out of scope, decided

- The decision helper's writer comes with the phase that produces it, as a
  new value of the same `settledBy` field and `decision.settle` action.
- Assumptions carry `guess` or `fact` as their basis in phase 2; a basis
  that names a project rule comes with project rules (phase 4b).
- A change after an ask is settled is a follow-up (`followUpOf`), which settles
  nothing: [DHLP-012](decision-helper.md#requirements). Rethink names its own
  ask through `ifAskId`.
- `sessions.listDecisions` stays a per-chat newest-100 view (reporting
  `complete: false` when older rows exist) without cursor paging;
  project-scoped log queries and cursor paging live on `decisions.listSettled`.

## Requirements

- **DSET-001**: Every writer that sends an answer to an agent's ask (a typed chat message, the decision page, a voice call, auto-pick) settles it through the one settle path under the chat's summary lock, asking the Cedar action `decision.settle`, and the ask has at most one confirmed outcome.
  Required scenarios: chat-reply-settles, pill-answer-settles, second-writer-finds-it-settled
- **DSET-002**: Auto-pick is admitted by `decision.settle` only when the agent allowed it, the recommended choice is easy to undo and picks no folder, the owner's auto-pick setting is on, the ask is not paused, and the wait counted from `shownAtMs` has passed.
  Required scenarios: auto-pick-when-due, auto-pick-refused-early, auto-pick-refused-hard-choice
- **DSET-003**: An answer that the agent's chat refused before taking it is left undelivered and the ask waits again; one whose fate is unknown after a restart is settled from the saved turn before another answer or a withdrawal, and while the saved turn cannot say, those are refused and tried again. A chat reply is refused when the policy or the saved turn cannot settle its waiting ask, rather than sent beside it; only a summary that cannot be read at all leaves the reply to go, as before.
  Required scenarios: refused-send-waits-again, restart-repairs-from-turn
- **DSET-004**: A decided outcome records who settled it (`settledBy`: chat, pill, voice, auto_pick) and the choice.
  Required scenarios: by-recorded-for-each-writer
- **DSET-005**: The decision log keeps every settled ask of a chat, with no per-chat cap, even after the chat is deleted, until removed by the person or with the project (matching `DSET-009`).
  Required scenarios: more-than-a-hundred-kept
- **DSET-006**: A newer ask replaces a live one and losing the chat withdraws it, each in one write under the summary lock.
  Required scenarios: newer-ask-replaces, lost-access-withdraws
- **DSET-007**: A message from the pill's Rethink (`returnsAsk` with `ifAskId`) settles that ask as returned, not decided: the outcome is `Returned { reason, settledBy, atMs }` with the person's words, the agent gets them as "Rethink: " and the words (the gateway adds the prefix, so every client's return reads the same to the agent; a return without words is refused), and `decision.settle` refuses a return from any writer but the pill. A return whose fate a restart left unknown is repaired as returned from the saved turn.
  Required scenarios: rethink-returns, return-refused-for-other-writers, return-repaired-as-returned
- **DSET-008**: An ask may list up to `MAX_ASK_ASSUMPTIONS` assumptions the agent made, each one line of at most `MAX_ASK_LINE_BYTES` with its basis (`guess` or `fact`); more, longer or empty ones are refused `ask_details`.
  Required scenarios: assumptions-kept, too-many-assumptions-refused
- **DSET-009**: The project decision log keeps one row per `askId` per project (channel) without a per-chat cap until deleted by the person or with the project; deleting a chat keeps its rows.
  Required scenarios: chat-delete-keeps-rows, project-delete-drops-rows
- **DSET-010**: `decisions.explain(askId, reason)` attaches or replaces the person's reason up to 10 minutes (`EXPLAIN_WINDOW_MS = 600_000`) after confirmation, admitted only for the principal who settled that ask through Cedar action `decisions.explain`, and refused on unsettled or taken-back asks.
  Required scenarios: explain-by-settler-within-window, explain-replaces-earlier, explain-refused-other-person, explain-refused-after-window, explain-refused-taken-back
- **DSET-011**: A press on an ask's card, in the menu-bar panel or on an access request in either window, names the ask it answers (`ifAskId`) and settles it as `pill`. So does the same press sent again. When that ask no longer waits, the agent gets nothing and a newer ask still waits. The panel leaves no message in the chat, keeps the draft and says the question is gone; the desktop window keeps the answer as not sent, saying the same.
  Required scenarios: late-panel-press-answers-nothing
- **DSET-012**: The message that settles an ask as decided keeps what it answered: the ask's id, its question, the label of every option and the one it names, or none for other words. It is part of the message, saved with the chat in the same write, never worked out by a client (one may show what it expects until the view says it, [PANELASK-019](../desktop/panel-permission-question.md)), and it stays what it was when the decision changes later. The message's text stays the whole answer. A message that sends the ask back keeps none, and so does one so long that the question no longer fits beside it. The same message sent again keeps what it kept first, and so does its turn run again after a restart. A view that leaves out the message's beginning leaves this out too.
  Required scenarios: a-message-keeps-what-it-answered, returned-keeps-nothing, sent-again-keeps-the-same, run-again-keeps-it, only-where-both-fit, cut-message-says-nothing, damaged-answer-refused

## Checks

| Rule | Scenario | Check |
| --- | --- | --- |
| DSET-001 | chat-reply-settles, pill-answer-settles, second-writer-finds-it-settled | `spec_dset_001_every_writer_settles_through_one_path_and_names_itself`; model `DecisionSettlement` (OneConfirmedOutcome, OneWriterAtATime) |
| DSET-002 | auto-pick-when-due, auto-pick-refused-early, auto-pick-refused-hard-choice | `spec_dset_002_auto_pick_settles_only_when_due_allowed_and_easy` (Cedar facts), `spec_dset_002_a_due_ask_is_answered_with_its_recommended_choice_unless_paused` (service: deadline from `shownAtMs` not `askedAtMs`, a pause that lands after the look holds the pick, a person's answer after the pick is refused); model AutoPickOnlyWhenAllowed with probes for a look that missed a pause and for dropped conditions |
| DSET-003 | refused-send-waits-again, restart-repairs-from-turn | `spec_dset_001_...` (bound answer never taken), `spec_dset_003_a_failed_decision_write_recovers_the_admitted_answer`, `spec_dset_003_a_retried_auto_pick_settles_the_answer_it_already_admitted`; model OutcomeMatchesLog |
| DSET-004 | by-recorded-for-each-writer | `spec_dset_001_...` (chat, pill, voice), `spec_dset_002_a_due_ask_...` (auto_pick); eval story DSET-004 answers from the Decisions view, from the card on the message box and with a plain message |
| DSET-005 | more-than-a-hundred-kept | `spec_dset_005_more_than_a_hundred_decisions_are_kept` |
| DSET-006 | newer-ask-replaces, lost-access-withdraws | `spec_dset_006_a_newer_ask_settles_the_one_it_replaces`, `spec_dset_006_a_withdrawn_ask_stops_waiting_and_another_ask_stays` (domain), `spec_dset_006_withdraw_takes_only_the_waiting_ask_of_that_person` (service: another person's ask and an answered one stay; the lost-access policy step and an unknown fate are not exercised here); model OneLiveAsk |
| DSET-007 | rethink-returns, return-refused-for-other-writers, return-repaired-as-returned | `spec_dset_007_only_the_pill_sends_an_ask_back` (service: a pill return ends as returned with its reason, a voice return is refused and the ask waits), `spec_dset_007_a_return_is_settled_only_from_the_pill` (Cedar, every writer), `spec_dset_007_a_return_whose_write_failed_is_repaired_as_returned` (replay repairs as returned; the same request without `returnsAsk` conflicts; `returnsAsk` without an ask is refused); model ReturnedOnlyByThePill with the probe that lets a typed chat message send an ask back; eval story DPILL-009 sends an ask back from the window |
| DSET-008 | assumptions-kept, too-many-assumptions-refused | `spec_dset_008_an_ask_lists_up_to_four_assumptions_with_their_basis` (kept on the row with their basis; a fifth is refused as `ask_details`, a multi-line one as `ask_not_one_line`); eval story DPILL-009 reads them on the conversation row |
| DSET-009 | chat-delete-keeps-rows, project-delete-drops-rows | `spec_dset_009_chat_delete_keeps_project_decision_log_and_project_delete_drops_it` |
| DSET-012 | a-message-keeps-what-it-answered, returned-keeps-nothing, sent-again-keeps-the-same, run-again-keeps-it, only-where-both-fit, cut-message-says-nothing, damaged-answer-refused | `spec_dset_001_...` (every writer's message says its ask and pick, own words name none), `spec_dset_007_only_the_pill_sends_an_ask_back` (a return keeps none), `spec_dset_003_a_failed_decision_write_recovers_the_admitted_answer` (sent again), `spec_dset_012_*` in `nessa-agent-domain`, `nessa-agent-ports`, `nessa-session-records`, `nessa-projection` and `reviewing/settle.rs` |
| DSET-010 | explain-by-settler-within-window, explain-replaces-earlier, explain-refused-other-person, explain-refused-after-window, explain-refused-taken-back | `spec_dset_010_explain_cedar_and_service_rules`; model `DecisionExplain` (OnlySettlerExplains, OnlyWithinExplainWindow, NeverExplainUnsettledOrTakenBack, LatestExplainWins) with 4 negative-control probes |
| DSET-011 | late-panel-press-answers-nothing | eval story `verification/eval/desktop/stories/panel-late-answer.ts` holds the newer question back from the panel and presses the old one; `prepared-operations.test.ts` (the row goes, the draft stays), `effects.test.ts` (the refusal is named), `owner-ask.test.tsx` and `access-request-card.test.tsx` (each press carries its ask) |
