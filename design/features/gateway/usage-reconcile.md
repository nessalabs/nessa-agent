# Reconcile the ledger with each provider's cost report

## User intent

An organization admin trusts the spend Nessa shows only if it matches what the
model provider bills. The egress ledger prices every request itself, so a
provider can still bill more than the ledger holds: a key used outside Nessa, a
fee the price book does not know, a request whose usage was lost. Once a day
the gateway compares each payer's ledger cost for a UTC day with the provider's
own cost report, books the cost the ledger does not explain on the
organization, so the organization's limit sees it, and shows it in
`usage.getSummary`.

The behaviour is modelled in `docs/state/services/gateway/usage-reconcile.md`
(`UsageReconcile.tla`, rules `ChargedOncePerDay` and `NoCostCountedTwice`, with
negative controls). The contract is
`docs/design/logical-gateway/enterprise-contracts.md` §2.11.

## Requirements

- **RECON-001** [model]: A provider day (payer, provider, UTC day) is written once, and an account's days are written in order with no gap. One transaction refuses a day the store clock is still inside, a day that still has an open permit and a day that is not the one after the account's last row, reads the ledger's cost for the day, inserts the row, and only when its own insert landed adds the unattributed cost to the organization account's settled cost for the day and month the store clock gives. The unattributed cost is `max(0, provider - ledger - carried in)`, and the day carries on `min(ledger, max(0, ledger + carried in - provider))`: a request admitted before midnight and billed after it is not counted twice, also when that happens night after night. A second writer changes nothing.
  Model rules: gateway-usage-reconcile#ChargedOncePerDay, gateway-usage-reconcile#NoCostCountedTwice
  Required scenarios: written-and-charged-once, waits-for-its-open-requests, under-the-ledger-is-carried-to-the-next-day, a-ledger-made-before-provider-days-gets-them-when-opened
- **RECON-002**: A run takes each report account's days in order, from the day after its last written day, at most 31 days a run, up to the last day that has been over for the settle delay (48 hours unless the accounts file says otherwise). An account with no day yet starts at that last day, so cost from before it was added is never charged; the ledger keeps that first day, so a first report that fails is asked again and never passed over. A day with no final report, an open permit or a failed report stops that account until the next run; other accounts go on.
  Required scenarios: the-days-due-follow-the-last-written-day-up-to-the-last-final-day, a-run-writes-each-final-day-in-order-and-stops-where-a-report-is-missing, a-new-account-keeps-its-first-day-until-it-is-written
- **RECON-003**: A provider's day is read from its documented cost report with the account's admin credential and scope: Anthropic's `GET /v1/organizations/cost_report` grouped by workspace (amounts in cents), OpenAI's `GET /v1/organization/costs` filtered by project (amounts in dollars). Amounts become micro-dollars rounded up, a credit (a negative amount) is taken off the day's sum, and a day's cost is never under zero. A day with no bucket is not final yet. A refused, unreachable or malformed report is an error and writes nothing.
  Required scenarios: the-anthropic-report-sums-one-workspace-over-every-page, the-anthropic-report-reads-the-default-workspace-and-days-not-there-yet, a-report-that-is-refused-down-or-malformed-is-an-error, the-openai-report-sums-a-project-in-dollars
- **RECON-004**: Each written day records its drift (provider minus ledger) as the metric `nessa.egress.reconcile_drift_micros`, and warns when the drift is over 1 % of the provider's cost or $1, whichever is more.
  Required scenarios: drift-alerts-over-one-percent-or-one-dollar-whichever-is-more
- **RECON-005**: The report accounts are an operator file, `<namespace>/egress/report-accounts.json` (or `NESSA_EGRESS_REPORT_ACCOUNTS`): each account names a payer, a provider, an admin key and the provider scope only Nessa uses. A file that is missing means no reconciliation; a file that is not the documented shape, names one payer and provider twice, names one workspace or project for two payers whatever their keys, or names one admin key's default scope for two payers (for OpenAI also the whole organization beside one of its projects) is refused whole.
  Required scenarios: the-report-accounts-file-names-payers-and-the-schedule

## Plan

- [x] `model` `UsageReconcile.tla` with six negative controls and five witnesses.
- [x] `store` `provider_days` in the egress ledger and `ProviderDays` on `Ledger` (SQLite and Postgres).
- [x] `reports` `ProviderUsageReport` with the Anthropic, OpenAI and fake adapters.
- [x] `job` `Reconciler` run by the leader's scheduler, hourly.
- [x] `summary` `usage.getSummary` answers `reconciledThrough` and `unattributedMicros`.
- [ ] `audit` The drift audit event, once `AuditSink` exists (P2-3 stage 3).
- [ ] `credentials` Report credentials in the deployment's secret store and a wire method to set them, in place of the operator file.
- [ ] `hosted` The job on a shared deployment, once its ledger is opened there (P2-H).

## Design notes

- `provider_days` and `provider_day_starts` are created when the ledger is opened if it was made before them (`Ledger::retrofitted`), so a local ledger from before this feature keeps its rows and answers `usage.getSummary`.
- A row is never rewritten. A provider that revises a day later is not followed, so the charge is made once and `CountersMatchLedger`'s unattributed term stays the sum of the rows written in a period.
- The charge lands on the period of the write, not of the day: a limit acts on what is known now, and the row's `checked_at_ms` says which period holds it. After the job was down for days, the days it catches up on are all charged on the day it catches up.
- A day carries on no more than its own ledger cost. A ledger that holds more than the provider bills for weeks (forfeits are charged at the reservation) must not hide outside spend for as long.
- A day that can never be written (a report that stays malformed, a permit left open under a live holder) holds its account there and `reconciledThrough` stops moving, which is what an admin sees. No day is skipped.
- `reconciledThrough` is asked for the accounts the file names now: an account with no day yet makes it null, and an account taken out of the file no longer holds it back. Its written days still count in `unattributedMicros`.
- Any open permit admitted in the day holds the day back, whoever pays, because a forward the provider already bills is not in the ledger until it settles. The 48 hour delay is far above the 15 minute stream timeout, so this is rare.
- The provider's cost report is the authority for what was billed, the ledger for what Nessa can attribute. The reconciler keeps neither: it stores the two sums it compared and the difference.
- Anthropic reports cost per workspace, not per key, so a payer needs a workspace only Nessa uses. OpenAI filters by project.
- Anthropic documents `/v1/organizations/cost_report` as the legacy report and points new integrations to `/v1/organizations/analytics/cost`. The legacy report is the one with a stable public shape for Console organizations today; the adapter is one file to replace.
- Money is parsed as decimal text, never through a float, and rounded up to the micro-dollar. OpenAI's amount is a JSON number and is read as its raw text.

## Verification

- Model: `node scripts/state-docs/check.mjs --models --page=gateway-usage-reconcile`, probes in `scripts/state-docs/probes/usage-reconcile.mjs`.
- RECON-001: `spec_recon_001_written_and_charged_once`, `spec_recon_001_waits_for_its_open_requests`, `spec_recon_001_under_the_ledger_is_carried_to_the_next_day` in `crates/nessa-model-egress/tests/ledger.rs`, which run the ledger contract suite's cases that every store runs on SQLite and Postgres (`a_provider_day_is_written_and_charged_once` with eight concurrent writers, `a_provider_day_waits_for_its_open_requests`, `a_provider_day_under_the_ledger_is_carried_to_the_next_day`) in `crates/nessa-model-egress/src/application/contract_tests/ledger.rs`.
- RECON-002 to RECON-005: `spec_recon_*` in `crates/nessa-model-egress/tests/reconcile.rs`, the adapters against a local HTTP server.
- `a_decimal_amount_becomes_micros_rounded_up`, `days_step_and_hold_instants` (domain).
- `spec_usesum_005_unattributed_cost_and_the_day_reconciled_through` (gateway).
- Eval story `verification/eval/enterprise/stories/usage-reconcile-reports.ts`: the fake provider serves a cost report, the leader's job charges the day once and `usage.getSummary` shows it.
