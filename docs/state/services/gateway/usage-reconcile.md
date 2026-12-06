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
  same transaction. What the ledger held over the provider's cost on the day
  before explains that much of the day's cost, so a request billed after
  midnight is not counted twice."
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
    Read: "A runner takes the first day without a row and reads, outside any
      transaction, whether it has a row, the period and the ledger's cost, and
      fetches the provider's report."
    Write: "The write transaction skips a day with an open permit, takes the day
      before's surplus, inserts the row unless one exists, and charges the store
      clock's period only when its own insert landed."
    BillNextDay: "The provider bills a request, admitted late on its day, on the next day."
    Settle: "The usage of a request admitted in the day arrives and its ledger row
      is written."
    Tick: "The store's clock rolls the period."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-06T11:45:06.290Z
  config: tla/services/gateway/UsageReconcile.cfg
  modelDigest: cb55dbc1c2ec8a74122b61e816e47412c00adc73545d540b08bc09f7d349ed65
  states: 1264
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
3. One store transaction (`ProviderDays::record`): refuse if the store clock
   is still inside the day, if a permit admitted in the day is still open, or
   if the day is not the one after the account's last row; read the ledger's
   `SUM(cost_micros)` for the payer, provider and day; take what the day
   before carried from its row; insert the `provider_days` row with the
   provider's cost, the ledger's cost, the unattributed cost `max(0, provider -
   ledger - carried in)` and what the day carries on, `min(ledger, max(0,
   ledger + carried in - provider))`; only if the insert landed, add the unattributed cost to the organization
   account's `settled` for the day and month the store clock gives.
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

- **The surplus of the day before is carried.** The ledger counts a request
  on the day it was admitted and the provider may bill it on the next. Compared
  day by day alone, the first day is under the ledger and charges nothing, and
  the second is over it by the request's whole cost (`NoCostCountedTwice`).
  A day carries on no more than its own ledger cost: a ledger that
  over-reserves for weeks must not hide outside spend for as long.
- **The carry is net of what the day took.** With a late request two nights
  running, the second day's provider cost is explained by the first day's
  carry, so its own ledger cost is still unbilled and must be carried whole.
  The row's two sums alone say nothing is left (`NoCostCountedTwice`).

## Bounded rule model

One payer, one provider, three days, a request of cost 1 admitted on each of
the first two days that the provider bills on its day or the next, extra
provider cost 0 or 1 on the first day, three runners that each run once, one
period roll before the first day is written.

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
| `BillNextDay`: the provider bills a request on the day after it was admitted | `CarryTheSurplus` | Compare a day's cost with that day's ledger rows alone | `NoCostCountedTwice` |
| `BillNextDay`: requests are billed a day late two nights running | `CarryNetOfUse` | Carry a day's ledger sum over its provider sum, whatever it took from the day before | `NoCostCountedTwice` |

## Negative controls and witnesses

| Probe | Expected to break |
| --- | --- |
| Decide the charge from a read made before the write transaction | `ChargedOncePerDay` |
| Charge the period read before the write transaction | `ChargedOncePerDay` |
| Write a day while a request admitted in it is still in flight | `NoCostCountedTwice` |
| Read the ledger's cost for the day before the write transaction | `NoCostCountedTwice` |
| Compare a day's cost with that day's ledger rows alone | `NoCostCountedTwice` |
| Carry a day's ledger sum over its provider sum, whatever it took from the day before | `NoCostCountedTwice` |
| Witness: a second runner reaches a day that is already written | `Witness` |
| Witness: a day is written with unattributed cost | `Witness` |
| Witness: a day is written after the period rolled | `Witness` |
| Witness: a day carries a surplus to the next | `Witness` |
| Witness: two days in a row carry a surplus | `Witness` |
