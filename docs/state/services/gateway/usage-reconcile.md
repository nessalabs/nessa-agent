---
id: gateway-usage-reconcile
title: "Charge each provider day's unexplained cost once"
kind: statechart
status: proposed
parent: gateway
summary: "Once a day the leader compares each payer's ledger cost for a UTC day
  with the provider's own cost report. One transaction writes the day's
  provider_days row and adds the cost the ledger does not explain to the
  organization account of the current period. The row is written once, only when
  no request admitted in the day is still open, from a ledger sum read in that
  same transaction."
sources:
  - docs/state/tla/services/gateway/UsageReconcile.tla
  - docs/state/tla/services/gateway/CostLimits.tla
  - docs/design/logical-gateway/enterprise-contracts.md
  - crates/nessa-model-egress/src/application/reconcile.rs
  - crates/nessa-model-egress/src/infrastructure/ledger_sql.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/UsageReconcile.tla
  config: tla/services/gateway/UsageReconcile.cfg
  steps:
    Read: "A runner reads, outside any transaction, whether the day has a row, the
      period and the ledger's cost, and fetches the provider's report."
    Write: "The write transaction skips a day with an open permit, inserts the row
      unless one exists, and charges the organization account of the store
      clock's period only when its own insert landed."
    Settle: "The usage of a request admitted in the day arrives and its ledger row
      is written."
    Tick: "The store's clock rolls the period."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-06T10:53:14.691Z
  config: tla/services/gateway/UsageReconcile.cfg
  modelDigest: 961d9977616ccde740d60199f0d646e8d429dd6f438656d7f7056f2d1567488b
  states: 128
  held:
    - TypeOK
    - ChargedOncePerDay
    - NoCostCountedTwice
    - Witness
  broke: []
  unchecked: []
---
# Charge each provider day's unexplained cost once

The egress ledger prices every model request itself. A provider may still bill
more than the ledger holds: a key used outside Nessa, a fee the price book
does not know, a request whose usage was lost. Reconciliation finds that cost
and books it on the organization, so the organization's limit sees it.

## One day

1. The leader's hourly job lists the report accounts: a payer, a provider, an
   admin credential and the provider scope only Nessa uses.
2. For each account it takes the next UTC day that has no row and has been
   over for the settle delay, and asks `ProviderUsageReport::day`. No answer
   yet means the day waits, and so do the days after it.
3. One store transaction (`ProviderDays::record`): refuse if a permit admitted
   in the day is still open; read the ledger's `SUM(cost_micros)` for the
   payer, provider and day; insert the `provider_days` row with the provider's
   cost, the ledger's cost and the unattributed cost `max(0, provider -
   ledger)`; only if the insert landed, add the unattributed cost to the
   organization account's `settled` for the day and month the store clock
   gives.
4. The job records the drift as the metric
   `nessa.egress.reconcile_drift_micros` and warns when it is over
   max(1 %, $1).

```mermaid
stateDiagram-v2
    [*] --> Waiting: the day is over
    Waiting --> Waiting: no final report, or a permit of the day is open
    Waiting --> Written: row inserted, unattributed cost charged once
    Written --> Written: a later runner finds the row and changes nothing
```

A row is never rewritten. A provider that revises a day later is not followed:
the day's row keeps the first final answer.

## What the model shows

- **The insert decides the charge.** Two leaders can both read "no row". The
  one whose insert does not land must not charge (`ChargedOncePerDay`).
- **The charge lands on the period of the write.** The row records when it was
  written, and `CountersMatchLedger`'s unattributed term for the organization
  is the rows written in that period. A period read earlier can be the one
  before (`ChargedOncePerDay`).
- **A day with an open permit waits.** The provider already bills a request in
  flight and the ledger does not hold it yet. Written then, its cost is
  unattributed now and a ledger row later (`NoCostCountedTwice`).
- **The ledger sum is read in the write transaction.** Read before, it can
  miss a row that settled in between (`NoCostCountedTwice`).

## Bounded rule model

One payer, one provider, one day with one request of cost 1 that the provider
bills, extra provider cost 0 or 1, two runners that each run once, one period
roll.

## Adversary actions

Each row is an action of the model that the design text gives an adversary
or a fault, the defence that stops it, and the negative control that removes
that defence and must break the named rule.
`scripts/state-docs/adversary-actions.test.mjs` checks that each action and
defence is in the model and that the control removes the defence.

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Write`: two leaders write the same day | `InsertGuardsCharge` | Decide the charge from a read made before the write transaction | `ChargedOncePerDay` |
| `Tick`: the period rolls between a runner's read and its write | `ChargeInWritePeriod` | Charge the period read before the write transaction | `ChargedOncePerDay` |
| `Settle`: a request of the day settles after the day was written | `WaitForOpenPermits` | Write a day while a request admitted in it is still in flight | `NoCostCountedTwice` |
| `Settle`: a request of the day settles between a runner's read and its write | `LedgerReadInWrite` | Read the ledger's cost for the day before the write transaction | `NoCostCountedTwice` |

## Negative controls and witnesses

| Probe | Expected to break |
| --- | --- |
| Decide the charge from a read made before the write transaction | `ChargedOncePerDay` |
| Charge the period read before the write transaction | `ChargedOncePerDay` |
| Write a day while a request admitted in it is still in flight | `NoCostCountedTwice` |
| Read the ledger's cost for the day before the write transaction | `NoCostCountedTwice` |
| Witness: a second runner reaches a day that is already written | `Witness` |
| Witness: a day is written with unattributed cost | `Witness` |
| Witness: a day is written after the period rolled | `Witness` |
