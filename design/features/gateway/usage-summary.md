# Usage summary for admins

## User intent

An organization admin sees, for a window of whole UTC days, what model
requests cost and how much work was done, for the organization, for each team
and for each person, so they can tell where the spend goes before they set a
cost limit. `usage.getSummary` answers it. The desktop "Usage and limits" tab
(P3-3b) is its first reader.

The spend comes from the egress ledger, which only the egress writes
(`docs/state/services/gateway/cost-limits.md`, `CountersMatchLedger`). This
feature adds reads only: no state, no writer, no cache. The contract is
`docs/design/logical-gateway/enterprise-contracts.md` §2.11 and §15.

## Requirements

- **USESUM-001**: A row is one subject's spend and work in the window. Spend is the ledger's rows admitted in the window that were charged (settled, or forfeit at the reservation). A refused request costs nothing and is not a request, a turn or an active chat here, whether the egress or the provider refused it, because the ledger writes both as `provider_refused`: a team's is what chats it owned cost, a person's is what turns they started cost, and a person's cost within a team adds up to that team's. Work is chats created (under the owner they were made for, by their creator), issues opened and issues moved from an open status to done or canceled (under the issue's owner; under a person only when a person did it). What an outside tracker did to a mirrored issue is not work done here and is not counted. A subject with work and no spend still has a row. The total is the whole organization, or the one team asked for.
  Required scenarios: rows-join-spend-and-work-by-subject, a-persons-cost-within-a-team-adds-up-to-the-teams
- **USESUM-002**: A window is `from` to `to` (exclusive), both real UTC dates, at least one day and at most 366. A team filter goes only with `by=person` and names a live team of the organization (not the root group, which is the organization). Anything else is refused and nothing is read.
  Required scenarios: a-window-is-whole-utc-days-at-most-366
- **USESUM-003**: Only an active admin who manages the gateway's credentials reads the summary (Cedar `usage.manage`). An installed plugin the person gave the usage right is the other caller ([APPRIGHT-007](plugin-rights.md)).
  Required scenarios: member-refused
- **USESUM-004**: Every count in the three sources lands in the total once and on at most one row, and paging by subject returns every row once in order, whatever the page size.
  Required scenarios: every-count-lands-once-and-pages-split-the-rows

- **USESUM-005**: The answer names the last UTC day every report account was checked through against its provider's cost report (`reconciledThrough`, null when there is no report account or one of them has no day yet), and the provider cost of the window's days that no ledger row explains (`unattributedMicros`, organization level, absent under a team filter). Unattributed cost is not part of any row or of the total.
  Required scenarios: unattributed-cost-and-the-day-reconciled-through

## Plan

- [x] `ledger-query` `UsageQuery::summary`: the groups, the whole and the newest settle time in one statement, so one snapshot on SQLite and Postgres.
- [x] `issue-activity` `IssueStore::activity`: opened and closed counts per owner and actor.
- [x] `chat-creations` `ConversationCreations::creations`: counts per creation owner and creator.
- [x] `handler` `usage.getSummary` joins the three by subject in a pure function and pages by subject key.
- [x] `wire` Move `usage.getSummary` out of `pending-wire.json` with its dispatch arm; `client.billing.getUsageSummary`.
- [x] `reconcile` `reconciledThrough` and `unattributedMicros` ([usage-reconcile.md](usage-reconcile.md)).
- [ ] `limit-steps` Stress steps `costLimitHard`, `costLimitLowered`, `costLimitLateUsage`, once team turns go through the egress (P2-5a PR 2c).

## Design notes

- The three sources are three stores, so the answer is three snapshots, one per source. Each count is a fact with one owner (the ledger row, the issue entry, the conversation row), and the summary keeps no copy.
- The ledger returns every group of the window and the handler pages the joined rows itself. A subject can have work and no spend, so the ledger cannot decide the page; ordering in one place also keeps SQLite and Postgres text order out of the cursor.
- `asOfMs` is the ledger's clock at the read.
- Each page is its own read of the three sources. One page's rows and total agree with each other; on a ledger that is changing, pages need not agree.
- A chat counts for the principal recorded as its creator, including chats that person's agents or events opened for them.
- Spend follows the team that owned the chat when the turn started, and a chat counts for the owner it was made for. Issues follow the issue's owner now, so moving a project moves its past issue counts with it.
- The rows counted are named from the domain (`LedgerOutcome::charged`, `Status::is_closed`), not restated in SQL.
- The root group is the organization, as it is for `budgets.set`: what it owns directly is in the total and on person rows, has no team row, and it cannot be the team filter. Person-owned chats and issues likewise count in the organization and person rows only.

## Verification

- `spec_usesum_001_rows_join_spend_and_work_by_subject`, `spec_usesum_001_a_persons_cost_within_a_team_adds_up_to_the_teams`, `spec_usesum_002_a_window_is_whole_utc_days_at_most_366`, `spec_usesum_003_member_refused`, `spec_usesum_005_unattributed_cost_and_the_day_reconciled_through`, `spec_usesum_004_every_count_lands_once_and_pages_split_the_rows` in `crates/nessa-gateway/tests/product/usage.rs`. The last enumerates every subset of eight source records under each grouping and every page size. Every answer is validated against `UsageGetSummaryResult` in `v1.json`.
- Ledger contract suite on SQLite and Postgres: `usage_sums_by_organization_team_and_person`, `usage_leaves_out_refusals_other_windows_and_other_organizations`.
- `activity_counts_what_each_actor_opened_and_closed_in_the_window` (issue store), `creations_count_each_creators_new_conversations_under_the_owner_they_were_made_for` (conversation store), `every_utc_day_reads_back_as_written`.
- Eval stories: `verification/eval/enterprise/stories/usage-summary-window.ts` and `verification/eval/enterprise/stories/usage-reconcile-reports.ts`.
