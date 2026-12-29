# Feature: Decision helper screens asks and answers the easy ones

## User intent

Each person in a project gets one hidden decision helper conversation that
screens open agent asks before they reach Decisions. The helper may
**surface** an ask (with stakes and a one-line "why you"), **return** it to
the coding agent when the person has turned returning on (off by default), or
**answer** it when the choice is easy to undo and the person chose to have the
helper answer those (off by default). The person sees each answer with its
reason and can change it.

Sources:

- Decisions v2 plan (phase 5: the helper screens asks).
- [Decision screens v2](../desktop/decision-screens-v2.md).
- [Settle an agent's ask](../../../docs/state/services/gateway/decision-settlement.md):
  the statechart and its TLA+ model `DecisionSettlement`.
- Issues: nessa-agent#2431, nessa-agent#2468.

## Observations and assumptions

- `metadata.sqlite3` (`crates/nessa-conversation-stores/src/infrastructure/schema.sql`,
  `PRAGMA user_version = 26`) stores `conversations.role`, `channel_helpers`,
  `helper_notes`, extended `helper_settings`, and screening/learn columns on
  `owner_decisions`. Alpha stores are reset, not migrated.
- `crates/nessa-conversation-core/src/decision_helper.rs` is the single
  zero-dependency production authority for screening state transitions, 20s
  deadline calculation, late-verdict dropping, `shownAtMs`-gated auto-pick due
  time, who settles an easy choice (`EasyChoices`), the next step for an owed learn or reason turn, and prediction agreement
  folding (checked by Kani). Whether a return or an answer is allowed is
  Cedar's decision alone; the core only says whether the ask is still
  screening.
- Dual-layer Cedar enforces helper isolation:
  `crates/nessa-conversation-stores/src/infrastructure/access_policy/cedar/` governs
  MCP/RPC actions (`helper.only_allowed_actions`, `decision.settle`), and
  `crates/nessa-conversation-stores/src/infrastructure/tool_policy/cedar/` via
  `DriveToolHook` governs native harness tools (`Nessa::Helper`, read-only
  native tools + exact helper MCP allowlist).
- Helper `prediction` is stored privately on `owner_decisions.prediction_json`
  and never serialized to any client RPC, log row, or overview item; only
  aggregate `totals.guessed` / `totals.predicted` cross the wire.

- Changing a helper setting or a helper note is a change to the person's own
  preferences, not an audited transition. What a helper does to an ask is kept
  on its row: `surface_cause`, the outcome and its actor, and who asked for it
  back and when (`reopened_by`, `reopened_at_ms`).
- For a decision in no project the helper sees the person's own chats that are in no
  project. Archived ones are left out.
- An agent whose tool calls Nessa cannot check one by one (`checked_source`)
  cannot run the helper. Its asks are shown at once, and it cannot be chosen.

- Who settles an easy-to-undo ask is one setting with one owner:
  `helper_settings.easy_choices` (`you`, `wait`, `helper`) with
  `easy_after_seconds`. Auto-pick reads the same row, so a project can differ
  from the defaults. It starts at `wait`, 300 seconds.
- A change of plan is an ordinary message that names its decision
  (`followUpOf`). The conversation keeps the whole message; the decision's row
  keeps its first 240 bytes, for the newest 16 changes.
- A change removed from the queue or stopped before the agent reads it leaves the
  decision, whoever ended it, and sending the same message again does not bring
  it back or push out a newer change.
- Only the person's own client can send a change. A grant to another gateway
  cannot, because its message is not the person's.
- A change is kept after its message is sent. If the gateway stops or its store
  fails between the two, the agent has the change and the decision's row does
  not, so the answer stays listed. The gateway logs a store failure.
- A change waits when the chat's turn or an earlier message is ahead of it. The
  window says so and does not offer Change again. A failed change is sent again
  under its own message id, also after Decisions was closed and opened.

## Out of scope, decided

- Telling the person outside Decisions that the helper answered. The list and
  the log show it.
- Undoing what the agent already did. A change is a message to the agent.

## Requirements

- **DHLP-001**: Before calling `decision_screen`, the helper reads project context strictly read-only (project instructions/memory, project chat, asking chat, other threads' summaries, project artifacts, confirmed rules, and repository files) with zero write tool calls. Removing a fact the ask depends on flips the verdict from `return` to `surface`. Ask text from coding agents is framed as untrusted data.
  Required scenarios: context-reads-and-verdict-flip, dual-layer-cedar-helper-isolation
- **DHLP-002**: Access asks and rule questions are never screened (`shownAtMs = askedAtMs` immediately). Screened asks are hidden from Decisions until surfaced while chat shows the question at once; a chat reply settles as `Decided by chat` and drops any late helper verdict. Seeded asks of each kind land in the right queue group (`Waiting on you`, `Rule questions`, `Not urgent`, `Sent back by the helper`), and returned asks offer `"Show me anyway"` once, in queue and log.
  Required scenarios: queue-groups-and-unscreened-kinds, chat-reply-while-screening-drops-late-verdict, access-and-rule-never-screened
- **DHLP-003**: A screened ask persists `screening_deadline_ms = askedAtMs + 20_000`. A restart-safe gateway clock sweeper surfaces any ask whose deadline passes, and the helper being turned off, its turn ending without a verdict, or a failed dispatch surfaces it immediately (`shownAtMs = now`). An ask that is answered, replaced or withdrawn while its screening turn is queued, running or still being sent stops that turn. Learn and reason turns share the helper's queue with screening, so a slow one can use up part of an ask's 20 seconds; the deadline still shows the ask. Auto-pick counts strictly from `shownAtMs`, never `askedAtMs`.
  Required scenarios: screening-timeout-surfaces-ask, helper-failure-or-off-surfaces-ask, auto-pick-counts-from-shown-at
- **DHLP-004**: `learn-<askId>` runs once, strictly after a decision is confirmed (`Decided` or `Returned`), never on bind or take-back, updating the person's helper notes. Settle, take back, settle, confirm runs exactly one learn turn. The turn is submitted under its stable id and closed only after the helper accepts it, and a failed send is retried for up to 24 hours. A helper that keeps failing does not hold up another's turns.
  Required scenarios: settle-takeback-confirm-learns-once, restart-recovery-learns-once, failing-helper-does-not-block-others
- **DHLP-005**: Helper `return` settles through `decision.settle` with `actor = helper`, `kind = returned`, only while the ask is screening, only when `sendBack` is on in Cedar (otherwise the helper is told `not_allowed` and the ask keeps screening), never for access asks, rule questions, or stale rule bases, and gated by `command_standing(SharedUse::Drive)` represent-owner standing; its message to the agent is marked as from the decision helper.
  Required scenarios: helper-return-cedar-and-standing
- **DHLP-006**: Each `(organization, project, person)` owns one hidden helper conversation (`conversations.role = 'decision_helper'`, `channel_helpers`) excluded from all chat lists and feeds, cleaned up on project uninstall/deletion, and routed to `asked_of` in group projects. A project that was removed gets no new helper.
  Required scenarios: helper-hidden-from-chat-lists, group-project-routes-to-asked-of, uninstall-cleans-helper-state
- **DHLP-007**: `decision_screen` stores `prediction` privately in `owner_decisions.prediction_json` and never returns it in any RPC or log row; Overview folds confirmed person decisions into `totals.guessed` / `totals.predicted` (`"Guessed your choice in X of Y decisions"`).
  Required scenarios: prediction-private-and-agreement-folded
- **DHLP-008**: `decisions.explain` triggers an exactly-once `reason-<askId>` helper turn (which may call `projects.changeRule` `propose`), and confirming a project rule converts matching helper notes into rule pointers (`ruleId`, `ruleRev`); a rule in someone's own default project changes only that person's notes, and a rule for all projects leaves notes as they are. People can inspect and delete notes (`decisions.deleteHelperNote`).
  Required scenarios: reason-turn-exactly-once-and-proposes-rule, rule-confirm-converts-matching-note, forget-helper-note
- **DHLP-009**: Helper settings support `screen`, `sendBack` (off by default), `askWhy`, `ruleQuestions`, and `model` (reusing `CatalogueModelPicker`), with per-project inherit/own overrides and `rev` CAS; every new and updated RPC/event frame-fits strictly within `MAX_PAYLOAD_BYTES` (65,536) with truthful `truncated` flags.
  Required scenarios: helper-settings-model-and-cas, payload-frame-fit-and-truncation, ui-helper-overview-and-bfs
- **DHLP-010**: Decisions lists what the helper sent back and what it answered, newest first, from every gateway in the workspace. It says when the list was cut or could not be read, and why "Show me anyway" did not work.
  Required scenarios: helper-list-says-what-it-knows
- **DHLP-011**: The helper may answer an ask only when the person chose `helper` for easy choices, screening is on, the choice it names is marked easy to undo (no undo information is not easy) and picks no folder, the ask is not an access or rule question, no project rule it rests on has changed, and it is still being screened. Cedar decides this in `decision.helper_answer_only_easy` and `decision.no_auto_on_stale_rule`. Otherwise the helper is told `not_allowed` or `dropped_late` and nothing is settled. The message to the agent says the helper answered and why, in one line, and the decision shows that reason. A learn turn says the outcome was the helper's own.
  Required scenarios: helper-answers-an-easy-choice, answer-refused-when-not-allowed
- **DHLP-012**: "Decided for you" lists each answer from the last 7 days with its choice, its reason and Change. Change sends "Change of plan: …", naming the question and the answer it changes, with `followUpOf`, which never settles a waiting ask, is refused with `ask_not_settled` unless that ask was decided in that chat and the policy `decision.follow_up_person_only` finds that the person it was asked of sent it, comes from the person's own client, and is kept once among the newest 16 changes of the decision. A change whose message ends before the agent reads it is no longer kept, whoever ended it, and a retried send neither brings it back nor pushes out a newer one. A change that cannot reach its chat says so. "Change my answer" after an auto-pick is the same follow-up.
  Required scenarios: change-follows-its-decision, change-says-why-not
- **DHLP-013**: One setting says who settles easy choices: the person, the agent's recommendation after a wait, or the helper with the same wait behind it. Settings and the helper's screen edit the same record with `rev` CAS, and a project can set its own.
  Required scenarios: one-easy-choice-setting
- **DHLP-014**: The helper's screen suggests the helper's answers only while it screens, is not already answering, and has guessed at least 80% of at least 20 decisions.
  Required scenarios: suggests-answering
- **DHLP-015**: However much a project holds, the helper gets its context and never an error for its size. One tool answer holds 32 KiB. When the context is larger, the longest parts are shortened first, to one common size, and `truncated` names each of them. A chat keeps its newest turns, and the first turn that does not fit whole is clipped and says so. When that turn's attachments alone are too large for what is left, the turn is left out, and `truncated` still names the chat. A rule, note or thread is left out whole, never cut short, because half a rule can say the opposite. Reading one chat or one artifact is held to the same size. The helper is told that when a missing part could change its verdict, it reads that part first or shows the question to the person.
  Required scenarios: long-chats-still-answered, any-part-long, told-what-missing-context-means

## Checks

| Rule | Scenario | Check |
| --- | --- | --- |
| DHLP-001 | context-reads-and-verdict-flip, dual-layer-cedar-helper-isolation | Eval story `[DHLP-001\|eval\|context-reads-and-verdict-flip]`; Cedar unit test `spec_dhlp_001_helper_access_and_tool_isolation`; `spec_dhlp_001_helper_reads_only_its_own_project_and_admitted_chats`, `spec_dhlp_001_ask_text_cannot_leave_its_untrusted_block`, `spec_dhlp_001_the_default_project_names_the_persons_own_chats_outside_projects`, `spec_dhlp_001_a_cut_chat_says_so`, `spec_dhlp_001_a_project_memory_file_that_cannot_be_read_is_named`, `spec_dhlp_001_the_helper_reads_the_start_of_an_artifact_and_says_when_it_is_cut` |
| DHLP-002 | queue-groups-and-unscreened-kinds, chat-reply-while-screening-drops-late-verdict, access-and-rule-never-screened | Eval story `[DHLP-002\|eval\|queue-groups-and-unscreened-kinds]`; `spec_dhlp_002_an_unshown_ask_takes_a_chat_reply_but_no_pill_and_drops_a_late_verdict`, `spec_dhlp_002_showing_an_ask_reaches_open_lists`; model `DecisionSettlement` (`AccessNeverScreened`, `NobodyActsOnAnUnshownAsk`); Kani `proof_access_and_rule_asks_never_screened`, `proof_late_verdict_always_dropped_and_settling_verdicts_only_eligible` |
| DHLP-003 | screening-timeout-surfaces-ask, helper-failure-or-off-surfaces-ask, auto-pick-counts-from-shown-at | Eval story `[DHLP-003\|eval\|screening-timeout-surfaces-ask]`; `spec_dhlp_003_a_passed_deadline_or_a_helper_turned_off_shows_the_ask`, `spec_dhlp_003_a_helper_that_fails_or_says_nothing_shows_the_ask_at_once`, `spec_dhlp_003_an_ask_replaced_while_screening_stops_its_turn`, `spec_dhlp_003_an_ask_withdrawn_while_screening_stops_its_turn`, `spec_dhlp_003_an_ask_settled_while_its_turn_is_being_sent_is_not_left_screening`; model `DecisionSettlement` (`NeverStuckScreening`, `ScreeningCanFinish`, `AutoPickOnlyWhenAllowed`); Kani `proof_screening_deadline_always_surfaces_when_due`, `proof_unshown_ask_never_has_auto_pick_due` |
| DHLP-004 | settle-takeback-confirm-learns-once, restart-recovery-learns-once, failing-helper-does-not-block-others | Eval story `[DHLP-004\|eval\|settle-takeback-confirm-learns-once]`; `spec_dhlp_004_a_confirmed_decision_is_learned_once_and_survives_a_failed_send`, `spec_dhlp_004_a_decision_made_while_the_helper_is_off_is_not_learned_later`, `spec_dhlp_004_a_helper_that_keeps_failing_does_not_hold_up_another`, `spec_dhlp_004_one_failed_turn_does_not_hold_up_the_next`; model `DecisionSettlement` (`LearnsOnlyConfirmed`, `LearnsOnce`, `ClosedMeansLearned`, `EveryDecisionLearned`, `ConfirmedCanLearn`); Kani `proof_owed_helper_turn_is_submitted_until_closed_and_never_unowed` |
| DHLP-005 | helper-return-cedar-and-standing | `spec_dhlp_005_a_return_needs_its_switch_and_is_the_helpers`, `spec_dhlp_005_another_persons_helper_cannot_screen_the_ask`; model `DecisionSettlement` (`ReturnedOnlyByPillOrHelper`) |
| DHLP-006 | helper-hidden-from-chat-lists, group-project-routes-to-asked-of, uninstall-cleans-helper-state | `spec_dhlp_006_the_helper_is_hidden_and_made_once_for_the_person_asked`, `spec_dhlp_006_a_group_projects_ask_goes_to_the_helper_of_the_person_asked`, `spec_dhlp_006_removing_an_apps_project_removes_every_persons_helper`, `spec_dhlp_006_a_removed_project_gets_no_new_helper` |
| DHLP-007 | prediction-private-and-agreement-folded | `spec_dhlp_007_prediction_privacy_and_agreement_counts`; Kani `proof_agreement_fold_bounded_and_exact` |
| DHLP-008 | reason-turn-exactly-once-and-proposes-rule, rule-confirm-converts-matching-note, forget-helper-note | `spec_dhlp_008_reason_turn_note_pointer_and_forget`, `spec_dhlp_008_show_anyway_works_once_and_leaves_the_queue` |
| DHLP-009 | helper-settings-model-and-cas, payload-frame-fit-and-truncation, ui-helper-overview-and-bfs | `spec_dhlp_009_helper_settings_model_cas`, gateway `MAX_PAYLOAD_BYTES` tests, Vitest `decision-insights.test.ts` (`checkReachable` BFS) & `decisions-v2.test.tsx` |
| DHLP-010 | helper-list-says-what-it-knows | Vitest `decision-insights-gateway.test.ts` and `decisions-v2.test.tsx` (`[DHLP-010\|test\|…]`) |
| DHLP-011 | helper-answers-an-easy-choice, answer-refused-when-not-allowed | Eval story `[DHLP-011\|eval\|helper-answers-an-easy-choice]`; `spec_dhlp_011_the_helper_answers_an_easy_choice_only_when_the_person_chose_that`, `spec_dhlp_011_an_answer_after_the_ask_is_shown_or_on_a_changed_rule_is_not_taken`, `spec_dhlp_011_a_reason_is_kept_on_one_line`; Cedar cases in `access_policy.rs`; model `DecisionSettlement` (`HelperOnlyEasyChoices`); Kani `proof_helper_answers_only_when_chosen_and_screening`, `proof_answer_never_settles_an_unscreened_kind` |
| DHLP-012 | change-follows-its-decision, change-says-why-not | The DHLP-011 eval story; `spec_dhlp_012_a_change_is_kept_once_and_leaves_the_waiting_ask_alone`, `spec_dhlp_012_only_the_newest_changes_are_kept_and_old_answers_leave_the_list`, `spec_dhlp_012_a_change_removed_before_the_agent_read_it_leaves_the_decision`, `spec_dhlp_012_a_change_dropped_with_its_share_leaves_the_decision`, `spec_dhlp_012_a_change_is_the_persons_own_turn`; Cedar `spec_dhlp_012_only_the_person_asked_sends_a_change`; Vitest `[DHLP-012\|test\|change-follows-its-decision]`, `[DHLP-012\|test\|change-says-why-not]`; model `DecisionSettlement` (`FollowUpsSettleOnlyTheirAsk`) |
| DHLP-013 | one-easy-choice-setting | `spec_dhlp_013_one_setting_owns_easy_choices_for_each_person_and_project`; gateway `easy_choices_are_each_persons_own_and_hold_to_their_bounds`; Vitest `[DHLP-013\|test\|one-easy-choice-setting]` |
| DHLP-014 | suggests-answering | Vitest `[DHLP-014\|model\|suggests-answering]` |
| DHLP-015 | long-chats-still-answered, any-part-long, told-what-missing-context-means | Eval story `[DHLP-015\|eval\|long-chats-still-answered]`; `spec_dhlp_015_two_long_chats_are_shortened_to_their_newest_turns_and_named`, `spec_dhlp_015_any_part_long_the_answer_fits_and_names_exactly_what_was_cut`, `spec_dhlp_015_the_helper_is_told_what_missing_context_means` |
