# Feature: Project rules

## User intent

A project rule is a short statement agents follow without asking, for example
"Keep the order of money events, even when it costs a day". People always see
"Rule" and "Make it a rule", never "tenet" (only the planning state model file
retains the name `DecisionTenets`). Rules live per project (channel), carry a
revision and full change history, are injected into every agent turn in that
project, and refuse asks that cite an outdated or unconfirmed rule revision.

Sources:

- Decisions v2 plan (phase 4b: project rules).
- [Decision screens v2](../desktop/decision-screens-v2.md).
- [Project rules and rule questions](../../../docs/state/services/gateway/decision-tenets.md):
  the statechart and its TLA+ model `DecisionTenets`.
- Issue: nessa-agent#2421.

## Observations and assumptions

- `metadata.sqlite3` (`crates/nessa-conversation-stores/src/infrastructure/schema.sql`,
  `PRAGMA user_version = 23`) is the single store for `project_rules`,
  `project_rule_history`, `project_rule_proposals`, `project_rule_questions`,
  and `helper_settings`. Alpha stores are reset, not migrated.
- `crates/nessa-conversation-core/src/project_rules.rs` owns the pure CAS
  transition, basis staleness, and rule-question eligibility rules (checked by
  Kani) and is called directly by `nessa-conversation`.
- `crates/nessa-conversation-stores/src/infrastructure/access_policy/cedar/decisions.cedar`
  owns every authorization decision for `projects.changeRule` and the Phase 4b
  `decision.settle` guards (`askKind == "rule"` and `staleRuleBasis`).
- A person's private decision reason stays exclusively in
  `owner_decisions.reason` and is never stored in shared rule tables.
- Product UI copy and product protocol names always use "rule" / "Make it a
  rule", never "tenet".

## Out of scope, decided

- Hidden per-person helper conversations, ask screening/returning/answering,
  and running `learn-<askId>` or `reason-<askId>` agent turns land in Phases 5
  and 6. Phase 4b provides the `DecisionHelperHook` seam invoked from
  `decisions.explain` (`on_decision_explained`) and rule confirmation
  (`on_rule_confirmed`).

## Requirements

- **PRUL-001**: Each project (channel) owns rule records (`id`, `text`, `state` in `confirmed`/`retired`/`declined`, monotonic `rev`, append-only `history`, structured `source`) and separate proposal records (`id`, `proposed_text`, `proposer`, optional `rule_id`, `base_rev`, `stale`). A person's private decision reason stays in `owner_decisions.reason` and is never stored in shared rule or proposal tables.
  Required scenarios: rule-history-and-revision, reason-never-in-shared-rule
- **PRUL-002**: Every rule mutation goes through one Cedar action `projects.changeRule`. The helper may only `propose` and `ask_question`; `confirm`, `reject`, `edit`, `retire`, and `decline` require a person who may decide in the project (personal owner or any active group member). Every committed rule change appends to `project_rule_history` and posts a concise line in the project chat (coordinator conversation).
  Required scenarios: cedar-rule-change-matrix, group-member-edits-retires-posts-chat
- **PRUL-003**: Editing, retiring, declining, and confirming a proposal are compare-and-set on `baseRev`. Stale edits and stale proposals are refused (`revision_moved`), shown out of date, and never applied.
  Required scenarios: stale-proposal-refused, stale-edit-refused
- **PRUL-004**: `projects.listRules` (and built-in MCP tool `project_rules`) returns confirmed project rules with their revisions. The gateway injects confirmed rules `(id, rev, text)` into every new agent turn's context in that project via `UserMessage.project_rules` without polluting visible user bubbles, and fires `DecisionHelperHook::on_rule_confirmed` on confirmation.
  Required scenarios: project-rules-read, rules-injected-every-turn
- **PRUL-005**: `OwnerAsk.assumptions[].basis` supports `rule { id, rev }`. `ask_owner` and `ask_on_issue` refuse any ask citing a rule that is not `confirmed` at that exact revision, returning a structured tool error (`rule_basis_moved`) naming current state, revision, and text without persisting the ask.
  Required scenarios: ask-citing-current-rule-accepted, ask-citing-stale-or-retired-rule-refused
- **PRUL-006**: `OwnerAsk.kind` supports `rule`. `decision.settle` refuses every non-person actor (`chat`, `pill`, `voice` only) for `kind == "rule"`, and refuses `auto_pick` and `helper` whenever any cited rule revision is stale (`staleRuleBasis`).
  Required scenarios: rule-question-person-only, auto-pick-refused-on-stale-rule
- **PRUL-007**: Rule questions (`kind == "rule"`) enforce at most one open per project, open only after a decision settles with a `guess` assumption, at most one per such decision, are never screened and never auto-picked; settling with `"Ask me each time"` sets the rule to `declined` and blocks further questions on it; the `ruleQuestions` helper setting disables them.
  Required scenarios: one-rule-question-after-guess, decline-blocks-future-questions, setting-disables-rule-questions
- **PRUL-008**: Every committed rule or proposal change advances the `projects.followRules` follow stream for open authenticated pages admitted for that project, and `decisions.explain` invokes `DecisionHelperHook::on_decision_explained` as the Phase 5 `reason-<askId>` seam.
  Required scenarios: rule-change-pushes-refresh, explain-reason-seam
- **PRUL-009**: Desktop UI renders assumption basis copy (`"From the #<project> rule …"`, `"Rule changed since this was asked"` with Rethink on the pill, `"A guess: no rule covers this"` with `"Make it a rule"` / `"Not true"`), `"Make it a rule for #<project>?"` + `"Just this once"` after saving a reason, a dedicated `Rule questions` queue group after blocking asks, and live Overview rules, proposals (flagging stale ones), guesses, and `nextQuestion`, with zero `"tenet"` in UI copy. A person can add a rule by hand to a project they choose, and edit or retire it, on the helper's screen.
  Required scenarios: ui-basis-and-rule-offer, ui-rule-questions-group, ui-overview-rules-live, add-rule
- **PRUL-010**: End-to-end conversation eval proves that a correction with a reason becomes a confirmed project rule, the next agent turn's context carries that rule at its revision, and an `ask_owner` citing an outdated revision is refused with the current revision and text.
  Required scenarios: correction-to-rule-and-stale-ask-refused

- **PRUL-011**: A person can keep a rule for all their projects. It is stored once, under the reserved project identifier `all` in that person's own scope, and `projects.listRules` and `projects.changeRule` accept `all` in place of a project. A project's rules in force are its own followed by the person's own for all projects when a person owns both the chat and the project; `projects.listRules`, `project_rules`, the per-turn context, citation checks and the overview's counts all use that one list. Rules for all projects never reach another person or a project owned by a group, not even through the person's own decision helper there, and a plugin reading a project is told them only when the access policy lets it read what is that person's in every project. They are not proposed, and no rule question asks about them. A change refreshes the person's waiting asks in every project. Each list holds at most 64, so a turn carries at most 128. On the helper's screen a new rule is for all projects unless a project is chosen, and inside a project such a rule is marked and changed as one.
  Required scenarios: rule-for-all-projects, rule-for-all-projects-ui

## Checks

| Rule | Scenario | Check |
| --- | --- | --- |
| PRUL-001 | rule-history-and-revision, reason-never-in-shared-rule | `spec_prul_001_rule_records_history_and_private_reason_isolation`; Kani `proof_cas_transition_rejects_stale_and_strictly_increments_rev` |
| PRUL-002 | cedar-rule-change-matrix, group-member-edits-retires-posts-chat | `spec_prul_002_rule_change_cedar_matrix`, `spec_prul_002_group_member_edits_retires_and_posts_chat`; model `DecisionTenets` (`ConfirmedOnlyByPerson`) |
| PRUL-003 | stale-proposal-refused, stale-edit-refused | `spec_prul_003_cas_rejects_stale_proposal_and_edit`; model `DecisionTenets` (`NoLostEdit`); Kani `proof_cas_transition_rejects_stale_and_strictly_increments_rev` |
| PRUL-004 | project-rules-read, rules-injected-every-turn | `spec_prul_004_project_rules_read_and_per_turn_injection` |
| PRUL-005 | ask-citing-current-rule-accepted, ask-citing-stale-or-retired-rule-refused | `spec_prul_005_ask_owner_validates_cited_rule_revision`; model `DecisionTenets` (`AcceptedBasisWasCurrent`, `ShownTenetIsCurrent`); Kani `proof_validate_cited_bases_matches_has_stale_rule_basis`, `proof_edit_or_retire_invalidates_prior_basis` |
| PRUL-006 | rule-question-person-only, auto-pick-refused-on-stale-rule | `spec_prul_006_settle_cedar_rule_question_and_stale_basis`, `spec_prul_006_auto_pick_refused_after_rule_change`; model `DecisionTenets` (`NoAutoOnChangedTenet`) |
| PRUL-007 | one-rule-question-after-guess, decline-blocks-future-questions, setting-disables-rule-questions | `spec_prul_007_rule_questions_lifecycle_and_setting`; model `DecisionTenets` (`OneQuestionAtATime`, `QuestionsFollowGuesses`, `NoQuestionAfterDecline`); Kani `proof_rule_question_eligibility_enforces_all_five_guards` |
| PRUL-008 | rule-change-pushes-refresh, explain-reason-seam | `spec_prul_008_rule_change_pushes_refresh_and_explain_hook` |
| PRUL-009 | ui-basis-and-rule-offer, ui-rule-questions-group, ui-overview-rules-live, add-rule | Vitest `decisions-v2.test.tsx`, `decision-insights.test.ts` (`checkReachable` BFS), `waiting-decisions.test.ts` |
| PRUL-011 | rule-for-all-projects, rule-for-all-projects-ui | `spec_prul_011_a_rule_for_all_projects_is_one_persons_and_holds_in_their_projects`, `spec_prul_011_a_turn_carries_a_full_project_and_a_full_list_for_all_projects`, `spec_prul_011_an_app_reading_its_own_project_is_not_told_the_persons_rules_for_all`; Vitest `decisions-v2.test.tsx`, `decision-insights-gateway.test.ts`; Eval story `project-rules.ts` |
| PRUL-010 | correction-to-rule-and-stale-ask-refused | Eval story `[PRUL-010|eval|correction-to-rule-and-stale-ask-refused]` |
