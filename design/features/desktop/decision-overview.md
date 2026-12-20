# Feature: Asking why, project decision log, and Overview

## User intent

When a person chooses against an agent's recommendation, the decision pill asks
one optional line ("Why B?", with dictation ready, skippable, at most three
times per window session). Every decision is kept in a project-scoped decision
log that outlives deleting individual chats and drops only when the person or
the project deletes it. Decisions gains an Overview computed directly from that
log on read, showing counts, decisions per day, a table by project, and
per-project recent decisions with the reasons given.

Sources:

- Decisions v2 handoff (phase 4): `claude.ai/artifact/TqktxkooNTcUXQxeRcwRUn`.
- Decisions v2 screens: `design/features/desktop/decision-screens-v2.md`.
- [Explain a settled decision](../../../docs/state/services/gateway/decision-explain.md):
  TLA+ model `DecisionExplain`.
- Issue: nessa-agent#2409.

## Observations and assumptions

- `owner_decisions` in `metadata.sqlite3` is the single project decision log:
  each row carries `project_id`, `organization_id`, `asked_of`, `settled_by_principal`,
  `settled_at_ms`, `reason`, `explained_at_ms`, `shown_at_ms`, `changes_json`,
  and `prediction_json`.
- Deleting a conversation (`erase`) removes its `summaries` row and tombstones
  it in `deletions` while keeping its `owner_decisions` rows. Deleting a project
  drops its `owner_decisions` rows.
- `decision.overview` stores no counters of its own; every total, daily bucket,
  per-project row, and recent item is folded from the project decision log on read.
- The 3-prompt-per-session limit on asking "Why?" is a desktop window fact
  (`decision-reason.tsx`), not a gateway limit.
- Helper screening/rules/notes arrive in phases 4b, 5, and 6; in phase 4,
  `DecisionInsightsSource` reports `helper.defaults = { screen: false, sendBack: false, answer: false, askWhy: true, ruleQuestions: false }`.

## Requirements

- **DOVR-001**: `decision.log(projectId?, cursor, limit)` pages the caller's
  project decision log rows (in a group project, rows whose `asked_of` is the
  caller), newest first, with opaque cursor paging.
  Required scenarios: log-pages-newest-first, group-project-filters-asked-of
- **DOVR-002**: `decision.overview(projectId?)` computes totals (`decided`,
  `byYou`, `byHelper`, `against`, `sentBack`, `guessed`, `predicted`, `rules`),
  the 14-day per-day series, and per-project summary totals over the same 14-day
  UTC reporting window directly from the project decision log on read (while
  `recent` lists the newest settled and returned rows from the project log), so
  every count equals a fold over the log and the daily buckets sum to `totals`.
  Required scenarios: overview-equals-log-fold, overview-filters-by-project
- **DOVR-003**: After a pick against the agent's recommendation settles, the
  pill asks "Why <letter>?" (optional, dictation-ready, skippable, at most 3
  times per window session) and submits the reason through `decision.explain`.
  Required scenarios: why-saves-reason, why-cap-per-session
- **DOVR-004**: Decisions › Overview reads `decision.overview` and `decision.log`
  through the gateway `DecisionInsightsSource` adapter, switches between All
  projects and any single project via the searchable project dropdown, and
  displays the saved reason on recent decisions.
  Required scenarios: overview-shows-counts-and-reason, overview-project-filter
- **DOVR-005**: Deleting a chat keeps its rows in the project decision log;
  deleting a project drops its rows.
  Required scenarios: chat-delete-keeps-rows, project-delete-drops-rows
- **DOVR-006**: Overview and the Why prompt pass accessibility checks at 1280 px
  and 320 px in Chromium and WebKit (accessible names, 4.5:1 contrast, 24 px
  targets, focus order, keyboard navigation across chart bars and the searchable
  project dropdown).
  Required scenarios: overview-a11y-chromium-webkit

## Checks

| Rule | Scenario | Check |
| --- | --- | --- |
| DOVR-001 | log-pages-newest-first, group-project-filters-asked-of | `crates/nessa-conversation` decision log store & service tests |
| DOVR-002 | overview-equals-log-fold, overview-filters-by-project | `crates/nessa-conversation` property tests folding arbitrary decision logs |
| DOVR-003 | why-saves-reason, why-cap-per-session | `verification/eval/desktop/stories/decision-overview.ts` + `decisions-v2.test.tsx` (`[DOVR-003|test|why-cap-per-session]`) |
| DOVR-004 | overview-shows-counts-and-reason, overview-project-filter | `verification/eval/desktop/stories/decision-overview.ts` |
| DOVR-005 | chat-delete-keeps-rows, project-delete-drops-rows | `crates/nessa-conversation` store tests |
| DOVR-006 | overview-a11y-chromium-webkit | `verification/eval/desktop/stories/decision-overview.ts` (1280 & 320 px, Chromium & WebKit) |
