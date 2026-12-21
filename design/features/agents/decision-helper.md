# Feature: Decision helper screens asks

## User intent

Each person in a project gets one hidden decision helper conversation that
screens open agent asks before they reach Decisions. In Phase 5, the helper may
**surface** an ask (with stakes and a one-line "why you") or **return** it to
the coding agent when the person has turned returning on (off by default).
Answering asks automatically stays off and disabled until Phase 6.

Sources:

- Decisions v2 plan (phase 5: the helper screens asks).
- [Decision screens v2](../desktop/decision-screens-v2.md).
- [Settle an agent's ask](../../../docs/state/services/gateway/decision-settlement.md):
  the statechart and its TLA+ model `DecisionSettlement`.
- Issue: nessa-agent#2431.

## Observations and assumptions

- `metadata.sqlite3` (`crates/nessa-conversation/src/infrastructure/schema.sql`,
  `PRAGMA user_version = 25`) stores `conversations.role`, `channel_helpers`,
  `helper_notes`, extended `helper_settings`, and screening/learn columns on
  `owner_decisions`. Alpha stores are reset, not migrated.
- `crates/nessa-conversation-core/src/decision_helper.rs` is the single
  zero-dependency production authority for screening state transitions, 20s
  deadline calculation, late-verdict dropping, `shownAtMs`-gated auto-pick due
  time, confirm-only exactly-once learn/reason dispatch, and prediction
  agreement folding (checked by Kani).
- Dual-layer Cedar enforces helper isolation:
  `crates/nessa-conversation/src/infrastructure/access_policy/cedar/` governs
  MCP/RPC actions (`helper.only_allowed_actions`, `decision.settle`), and
  `crates/nessa-conversation/src/infrastructure/tool_policy/cedar/` via
  `DriveToolHook` governs native harness tools (`Nessa::Helper`, read-only
  native tools + exact helper MCP allowlist).
- Helper `prediction` is stored privately on `owner_decisions.prediction_json`
  and never serialized to any client RPC, log row, or overview item; only
  aggregate `totals.guessed` / `totals.predicted` cross the wire.

## Out of scope, decided

- Helper verdict `answer` (answering easy-to-undo choices automatically),
  `"Decided for you"` queue rows, `followUpOf` change notes, and unifying
  auto-pick with helper `answer` belong to Phase 6.

## Requirements

- **DHLP-001**: Before calling `decision_screen`, the helper reads project context strictly read-only (project instructions/memory, project chat, asking chat, other threads' summaries, project artifacts, confirmed rules, and repository files) with zero write tool calls. Removing a fact the ask depends on flips the verdict from `return` to `surface`. Ask text from coding agents is framed as untrusted data.
  Required scenarios: context-reads-and-verdict-flip, dual-layer-cedar-helper-isolation
- **DHLP-002**: Access asks and rule questions are never screened (`shownAtMs = askedAtMs` immediately). Screened asks are hidden from Decisions until surfaced while chat shows the question at once; a chat reply settles as `Decided by chat` and drops any late helper verdict. Seeded asks of each kind land in the right queue group (`Waiting on you`, `Rule questions`, `Not urgent`, `Sent back by the helper`), and returned asks offer `"Show me anyway"` in queue and log.
  Required scenarios: queue-groups-and-unscreened-kinds, chat-reply-while-screening-drops-late-verdict, access-and-rule-never-screened
- **DHLP-003**: A screened ask persists `screening_deadline_ms = askedAtMs + 20_000`. A restart-safe gateway clock sweeper surfaces any ask whose deadline passes, and any helper-off, failure, or budget-exhausted condition surfaces immediately (`shownAtMs = now`). Auto-pick counts strictly from `shownAtMs`, never `askedAtMs`.
  Required scenarios: screening-timeout-surfaces-ask, helper-failure-or-off-surfaces-ask, auto-pick-counts-from-shown-at
- **DHLP-004**: `learn-<askId>` is dispatched at most once and strictly after a decision is confirmed (`Decided` or `Returned`), never on bind or take-back, updating the person's helper notes. Settle, take back, settle, confirm runs exactly one learn turn.
  Required scenarios: settle-takeback-confirm-learns-once, restart-recovery-learns-once
- **DHLP-005**: Helper `return` settles through `decision.settle` with `actor = helper`, `kind = returned`, only while the ask is screening, only when `sendBack` is on in Cedar, never for access asks, rule questions, or stale rule bases, and gated by `command_standing(SharedUse::Drive)` represent-owner standing; its message to the agent is marked as from the decision helper. Verdict `answer` is refused until Phase 6.
  Required scenarios: helper-return-cedar-and-standing, helper-answer-refused-phase-5
- **DHLP-006**: Each `(organization, project, person)` owns one hidden helper conversation (`conversations.role = 'decision_helper'`, `channel_helpers`) excluded from all chat lists and feeds, cleaned up on project uninstall/deletion, and routed to `asked_of` in group projects.
  Required scenarios: helper-hidden-from-chat-lists, group-project-routes-to-asked-of, uninstall-cleans-helper-state
- **DHLP-007**: `decision_screen` stores `prediction` privately in `owner_decisions.prediction_json` and never returns it in any RPC or log row; Overview folds confirmed person decisions into `totals.guessed` / `totals.predicted` (`"Guessed your choice in X of Y decisions"`).
  Required scenarios: prediction-private-and-agreement-folded
- **DHLP-008**: `decision.explain` triggers an exactly-once `reason-<askId>` helper turn (which may call `rule.change` `propose`), and confirming a project rule converts matching helper notes into rule pointers (`ruleId`, `ruleRev`). People can inspect and delete notes (`decision.forgetNote`).
  Required scenarios: reason-turn-exactly-once-and-proposes-rule, rule-confirm-converts-matching-note, forget-helper-note
- **DHLP-009**: Helper settings support `screen`, `sendBack` (off by default), `answer` (off and disabled until Phase 6), `askWhy`, `ruleQuestions`, and `model` (reusing `CatalogueModelPicker`), with per-project inherit/own overrides and `rev` CAS; every new and updated RPC/event frame-fits strictly within `MAX_PAYLOAD_BYTES` (65,536) with truthful `truncated` flags.
  Required scenarios: helper-settings-model-and-cas, payload-frame-fit-and-truncation, ui-helper-overview-and-bfs

## Checks

| Rule | Scenario | Check |
| --- | --- | --- |
| DHLP-001 | context-reads-and-verdict-flip, dual-layer-cedar-helper-isolation | Eval story `[DHLP-001\|eval\|context-reads-and-verdict-flip]`; Cedar unit tests `spec_dhlp_001_helper_access_and_tool_isolation` |
| DHLP-002 | queue-groups-and-unscreened-kinds, chat-reply-while-screening-drops-late-verdict, access-and-rule-never-screened | Eval story `[DHLP-002\|eval\|queue-groups-and-unscreened-kinds]`; model `DecisionSettlement` (`AccessNeverScreened`, `NobodyActsOnAnUnshownAsk`); Kani `proof_access_and_rule_asks_never_screened`, `proof_late_verdict_always_dropped` |
| DHLP-003 | screening-timeout-surfaces-ask, helper-failure-or-off-surfaces-ask, auto-pick-counts-from-shown-at | Eval story `[DHLP-003\|eval\|screening-timeout-surfaces-ask]`; model `DecisionSettlement` (`NeverStuckScreening`, `ScreeningCanFinish`, `AutoPickOnlyWhenAllowed`); Kani `proof_screening_deadline_always_surfaces_when_due`, `proof_unshown_ask_never_has_auto_pick_due` |
| DHLP-004 | settle-takeback-confirm-learns-once, restart-recovery-learns-once | Eval story `[DHLP-004\|eval\|settle-takeback-confirm-learns-once]`; model `DecisionSettlement` (`LearnsOnlyConfirmed`, `LearnsOnce`, `EveryDecisionLearned`, `ConfirmedCanLearn`); Kani `proof_learn_and_reason_exactly_once_and_confirm_only` |
| DHLP-005 | helper-return-cedar-and-standing, helper-answer-refused-phase-5 | `spec_dhlp_005_helper_return_cedar_standing_and_answer_refused`; model `DecisionSettlement` (`ReturnedOnlyByPillOrHelper`) |
| DHLP-006 | helper-hidden-from-chat-lists, group-project-routes-to-asked-of, uninstall-cleans-helper-state | `spec_dhlp_006_helper_hidden_group_routing_and_cleanup` |
| DHLP-007 | prediction-private-and-agreement-folded | `spec_dhlp_007_prediction_privacy_and_agreement_counts`; Kani `proof_agreement_fold_bounded_and_exact` |
| DHLP-008 | reason-turn-exactly-once-and-proposes-rule, rule-confirm-converts-matching-note, forget-helper-note | `spec_dhlp_008_reason_turn_note_pointer_and_forget` |
| DHLP-009 | helper-settings-model-and-cas, payload-frame-fit-and-truncation, ui-helper-overview-and-bfs | `spec_dhlp_009_helper_settings_model_cas`, gateway `MAX_PAYLOAD_BYTES` tests, Vitest `decision-insights.test.ts` (`checkReachable` BFS) & `decisions-v2.test.tsx` |
