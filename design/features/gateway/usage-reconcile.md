# Reconcile the ledger with each provider's cost report

## User intent

An organization admin trusts the spend Nessa shows only if it matches what the
model provider bills. The egress ledger prices every request itself, so a
provider can still bill more than the ledger holds: a key used outside Nessa, a
fee the price book does not know, a request whose usage was lost. Once a day
the gateway compares each payer's ledger cost for a UTC day with the provider's
own cost report, books the cost the ledger does not explain on the
organization, so the organization's limit sees it, and shows it in
`usage.summary`.

The behaviour is modelled in `docs/state/services/gateway/usage-reconcile.md`
(`UsageReconcile.tla`, rules `ChargedOncePerDay` and `NoCostCountedTwice`, with
negative controls). The contract is
`docs/design/logical-gateway/enterprise-contracts.md` §2.11.

## Requirements

- **RECON-001**: A provider day (payer, provider, UTC day) is written once. One transaction refuses a day that still has an open permit, reads the ledger's cost for the day, inserts the row, and only when its own insert landed adds `max(0, provider - ledger)` to the organization account's settled cost for the day and month the store clock gives. A second writer changes nothing. A provider cost under the ledger's charges nothing.
  Required scenarios: written-and-charged-once, waits-for-its-open-requests, under-the-ledger-charges-nothing
- **RECON-002**: A run takes each report account's days in order, from the day after its last written day (at most 31 days back) up to the last day that has been over for the settle delay (48 hours unless the accounts file says otherwise). A day with no final report, an open permit or a failed report stops that account until the next run; other accounts go on.
  Required scenarios: the-days-due-follow-the-last-written-day-up-to-the-last-final-day, a-run-writes-each-final-day-in-order-and-stops-where-a-report-is-missing
- **RECON-003**: A provider's day is read from its documented cost report with the account's admin credential and scope: Anthropic's `GET /v1/organizations/cost_report` grouped by workspace (amounts in cents), OpenAI's `GET /v1/organization/costs` filtered by project (amounts in dollars). Amounts become micro-dollars rounded up. A day with no bucket is not final yet. A refused, unreachable or malformed report is an error and writes nothing.
  Required scenarios: the-anthropic-report-sums-one-workspace-over-every-page, the-anthropic-report-reads-the-default-workspace-and-days-not-there-yet, a-report-that-is-refused-down-or-malformed-is-an-error, the-openai-report-sums-a-project-in-dollars
- **RECON-004**: Each written day records its drift (provider minus ledger) as the metric `nessa.egress.reconcile_drift_micros`, and warns when the drift is over 1 % of the provider's cost or $1, whichever is more.
  Required scenarios: drift-alerts-over-one-percent-or-one-dollar-whichever-is-more
- **RECON-005**: The report accounts are an operator file, `<namespace>/egress/report-accounts.json` (or `NESSA_EGRESS_REPORT_ACCOUNTS`): each account names a payer, a provider, an admin key and the provider scope only Nessa uses. A file that is missing means no reconciliation; a file that is not the documented shape is refused whole.
  Required scenarios: the-report-accounts-file-names-payers-and-the-schedule

## Plan

- [x] `model` `UsageReconcile.tla` with four negative controls and three witnesses.
- [x] `store` `provider_days` in the egress ledger and `ProviderDays` on `Ledger` (SQLite and Postgres).
- [x] `reports` `ProviderUsageReport` with the Anthropic, OpenAI and fake adapters.
- [x] `job` `Reconciler` run by the leader's scheduler, hourly.
- [x] `summary` `usage.summary` answers `reconciledThrough` and `unattributedMicros`.
- [ ] `audit` The drift audit event, once `AuditSink` exists (P2-3 stage 3).
- [ ] `credentials` Report credentials in the deployment's secret store and a wire method to set them, in place of the operator file.
- [ ] `hosted` The job on a shared deployment, once its ledger is opened there (P2-H).

## Design notes

- A row is never rewritten. A provider that revises a day later is not followed, so the charge is made once and `CountersMatchLedger`'s unattributed term stays the sum of the rows written in a period.
- The charge lands on the period of the write, not of the day: a limit acts on what is known now, and the row's `checked_at_ms` says which period holds it.
- Any open permit admitted in the day holds the day back, whoever pays, because a forward the provider already bills is not in the ledger until it settles. The 48 hour delay is far above the 15 minute stream timeout, so this is rare.
- The provider's cost report is the authority for what was billed, the ledger for what Nessa can attribute. The reconciler keeps neither: it stores the two sums it compared and the difference.
- Anthropic reports cost per workspace, not per key, so a payer needs a workspace only Nessa uses. OpenAI filters by project.
- Anthropic documents `/v1/organizations/cost_report` as the legacy report and points new integrations to `/v1/organizations/analytics/cost`. The legacy report is the one with a stable public shape for Console organizations today; the adapter is one file to replace.
- Money is parsed as decimal text, never through a float, and rounded up to the micro-dollar.

## Verification

- Model: `node scripts/state-docs/check.mjs --models --page=gateway-usage-reconcile`, probes in `scripts/state-docs/probes/usage-reconcile.mjs`.
- RECON-001: ledger contract suite on SQLite and Postgres (`a_provider_day_is_written_and_charged_once` with eight concurrent writers, `a_provider_day_waits_for_its_open_requests`, `a_provider_day_under_the_ledger_charges_nothing`) in `crates/nessa-model-egress/src/application/contract_tests/ledger.rs`.
- RECON-002 to RECON-005: `spec_recon_*` in `crates/nessa-model-egress/tests/reconcile.rs`, the adapters against a local HTTP server.
- `a_decimal_amount_becomes_micros_rounded_up`, `days_step_and_hold_instants` (domain).
- `spec_usage_005_unattributed_cost_and_the_day_reconciled_through` (gateway).
- Stress step `usageReconcile`: the fake provider serves a cost report, the leader's job charges the day once and `usage.summary` shows it.
