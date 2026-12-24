# Cost limits and model usage over the wire

## User intent

An organization admin caps what model requests may cost, for the whole
organization, one team or one person, per UTC day or month, and reads what
each request cost. The egress enforces the limits when it admits a request
(P2-5a PR 1); this feature is the admin's side: `budgets.list/set/remove` and
`usage.listModelRequests`, answered by the leader from the egress ledger.

The limits and counters are the CostLimits and ModelEgressBudget models
(`docs/state/services/gateway/cost-limits.md`); the leader only writes limits
through the store's compare-and-set and reads what the egress booked. The
contract is `docs/design/logical-gateway/enterprise-contracts.md` §2.1.1, §5
and §15.

## Requirements

- **BUDGET-001** [model]: A limit change applies only at the revision the admin read, and every admission after it is held to it. A `requestId` names one command: its retry answers its first result, the same id with another command is refused, and removing no limit moves no revision.
  Model rules: gateway-cost-limits#HardCapAtEveryAdmission
  Required scenarios: set-list-remove-at-the-revision-read, request-id-names-one-command
  Tier: pr
- **BUDGET-002**: A limit names the organization, a live team that is not the root group, or a person with an active membership; anything else is refused `budget_subject_not_found` or `invalid_request`.
  Required scenarios: live-team-or-active-person
  Tier: pr
- **BUDGET-003**: `usage.listModelRequests` pages the organization's rows in admission order, never past a request still open, filtered by time, conversation and direct owner (the root group is every row), and every row it answers matches `ModelUsageRow` in `v1.json`, including a request that named no model and a provider request id it could not carry.
  Required scenarios: usage-rows-on-the-wire
- **BUDGET-004**: Only an active admin who manages the gateway's credentials reads usage or changes limits (Cedar `usage.manage`). An installed plugin the person gave the usage right is the other caller ([APPRIGHT-007](plugin-rights.md)).
  Required scenarios: member-refused

## Plan

- [x] `wire` Move the four methods out of `pending-wire.json` with their handler.
- [x] `ledger-reads` A `UsageRead` port: rows, every account, the current periods' spend.
- [x] `one-command` Keep each limit request's command fingerprint; answer a retry before the subject check.
- [x] `one-place` One owner (`Place`) for where the ledger lives, opened by the leader on first use.
- [ ] `in-process` Run the egress in-process locally, so one process holds the ledger (next PR).

## Adversarial review

Three local review rounds, then a final pass (Codex out of quota). The findings
came from two causes. Hand-written mapping at the wire boundary (a storage
spelling sent as a wire enum, unbounded strings) is now checked by validating
every answer the handler tests read against its `v1.json` definition. Two
readers of where the ledger lives could open two ledgers; `Place` is now the
one owner.

## Verification

- `spec_budget_001_set_list_remove_at_the_revision_read`, `spec_budget_001_request_id_names_one_command`, `spec_budget_002_live_team_or_active_person`, `spec_budget_003_usage_rows_on_the_wire`, `spec_budget_004_member_refused` in `crates/nessa-gateway/tests/product/budgets.rs`.
- Ledger contract suite on SQLite and Postgres (`crates/nessa-model-egress/src/application/contract_tests/ledger.rs`): `a_request_id_names_one_command`, `removing_no_limit_changes_nothing`, `a_limit_carries_the_revision_that_set_it`, `spend_reads_only_the_current_periods`, `rows_filter_by_owning_group`.
- Cedar evaluator tests for the permissions of administration in `crates/nessa-auth/src/adapters/cedar/evaluator_tests.rs`.
- Eval stories `verification/eval/enterprise/stories/budgets-at-revision.ts`, `budgets-one-command.ts` and `budgets-subjects.ts` hold BUDGET-001 and BUDGET-002 on the wire through a running gateway. A deleted team and a removed person are not tried on the wire yet: deleting a group needs the conversation service, which a world starts only with an agent (`agent.mock`), and a local gateway leaves removing people to its identity provider (`world.hosted`). No check holds those two cases yet, in process or on the wire: they are owed with `agent.mock` and `world.hosted`. Usage paging (BUDGET-003) is held in process only by `spec_budget_003_usage_rows_on_the_wire`; a wire story needs booked rows, which need a model request through the egress (`agent.apiKeyTurn`).
