---
id: gateway-cost-limits
title: "Hold every org, team and person cost limit at the egress proxy"
kind: statechart
status: proposed
parent: gateway
summary: "Each model request draws on the org (all of the org's spend), its
  owning team and its initiating person. The egress store admits it in one
  transaction that locks every applicable account row in a fixed order, reads
  each limit and counter under those locks, and refuses unless every limited
  account has room for the reservation. Counters are booked on every applicable
  account, limited or not, so a limit set mid-period sees the period's real
  spend; they stay an exact index of the ledger, booked in the period the
  request was admitted in."
sources:
  - docs/state/tla/services/gateway/CostLimits.tla
  - docs/state/tla/services/gateway/ModelEgressBudget.tla
  - docs/adr/todo/1705-logical-gateway-per-organization.md
  - crates/nessa-model-egress/src/domain/budget.rs
  - crates/nessa-model-egress/src/application/ports.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/CostLimits.tla
  config: tla/services/gateway/CostLimits.cfg
  steps:
    Read: "Before its transaction a proxy computes a snapshot of each applicable
      account's counted spend and limit."
    Admit: "The admission transaction locks every applicable account row of the
      current period, checks room under the locks and writes a permit of W on
      each."
    Refuse: "The admission transaction finds no room on some limited account and
      writes a refusal row; no permit."
    SetLimit: "An admin sets a first limit on a person who had none, mid-period
      (budgets.set)."
    Tick: "The store's clock rolls the period."
    Settle: "Usage arrives, possibly after the period rolled: one ledger row, the
      permit freed on its period, the cost added to a settled counter."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T12:00:01.229Z
  config: tla/services/gateway/CostLimits.cfg
  modelDigest: 9507d55b6145c65c1e8b8b00f1b70f733d0584a7865229c04e8c476b887959ad
  states: 1548
  held:
    - TypeOK
    - HardCapAtEveryAdmission
    - CountersMatchLedger
    - Witness
  broke: []
  unchecked: []
---
# Hold every org, team and person cost limit at the egress proxy

ModelEgressBudget gives each forward one permit on its payer's account. Cost
limits add accounts: the org (every model request of the org, whoever pays),
the owning team (chats that team owns directly) and the person (turns that
person started, whoever pays). Which accounts apply is fixed at turn start in
`TeamTurnFacts.accounts` and carried by the turn token. Limits live only in
the egress store (`cost_limits`), written by `budgets.set` and read inside
the admission transaction; nothing caches them.

## One request

1. The egress proxy has verified the turn token: (deployment, store
   incarnation, conversation, turn, run epoch, accounts, payer).
2. One store transaction: the store clock gives the period keys; `SELECT ...
   FROM budget_accounts WHERE key IN (...) ORDER BY key FOR UPDATE`; for each
   locked account with a limit, refuse if `settled + reserved + W > limit`
   (insert `budget_refusals`, answer 403 `nessa_budget_exhausted`); else
   insert the permit naming every applicable account and period key and add
   W to each `reserved`, limited or not. An account row is created on first
   use (`INSERT ... ON CONFLICT DO NOTHING` before the lock).
3. Forward. Usage arrives: one transaction inserts the ledger row (`ON
   CONFLICT (request_id) DO NOTHING`), moves W out of `reserved` and the cost
   into `settled` on the permit's own period keys, and deletes the permit.
4. The leader reads `budget_refusals` (wake on scope `budget`, then read) and
   ends the turn with `budgetExhausted`.

```mermaid
stateDiagram-v2
    [*] --> Locked: admission transaction (rows locked in key order)
    Locked --> Refused: some limited account has settled + reserved + W > limit
    Locked --> InFlight: permit W on org, team, person; reserved += W
    InFlight --> Settled: row in the admission period; reserved -= W; settled += cost
    InFlight --> Forfeit: no usage; row of W (ModelEgressBudget)
```

## What the model shows

- **Every applicable account is checked, and every one is locked.** Checking
  only the payer lets a person or org cap be passed. Locking only the team
  row and taking the org and person counters from a snapshot lets two turns
  of two people both take the last room on the org account.
- **The limit is read under the locks.** A limit read outside the
  transaction (a cache, or a separate `limits()` call) admits against no
  limit after an admin set one.
- **Counters are booked on every applicable account, not only on limited
  ones.** Booked only where a limit exists, a person's counters stay at zero
  until an admin sets their first limit mid-period; the counters then no
  longer index the ledger (`CountersMatchLedger`), and with that check set
  aside the new limit is overrun by the spend it never saw
  (`HardCapAtEveryAdmission`).
- **Counters are booked on the permit's period.** Booked in the arrival
  period, `settled + reserved` stops matching the rows of each period, and
  admission then reads a wrong number (`CountersMatchLedger`).
- Setting or lowering a limit never cuts a request already in flight; it
  binds every request admitted after the change (`HardCapAtEveryAdmission`).
- The organization account has one more writer, the daily reconciliation
  ([usage-reconcile](usage-reconcile.md)). It adds the cost a provider billed
  that no ledger row explains to the organization's `settled`, in the period it
  writes the day in. For that account `CountersMatchLedger` reads `settled ==
  SUM(cost_micros) + SUM(unattributed_micros)`, the second sum over the
  `provider_days` rows written in the period. This model keeps the first term
  and `UsageReconcile` checks the second (`ChargedOncePerDay`).

## Bounded rule model

Two proxies, two concurrent turns of two people in one team (accounts org,
team, px, py; limits org 4, team 4, py 4, px none until an admin sets 2),
reservation W = 2 and costs
1..2 (a true worst case; the excess is ModelEgressBudget's `excess`
scenario), two requests, one period roll, one limit change. Forfeit is
checked by ModelEgressBudget and left out here.

## Adversary actions

Each row is an action of the model that the design text gives an adversary
or a fault, the defence that stops it, and the negative control that removes
that defence and must break the named rule.
`scripts/state-docs/adversary-actions.test.mjs` checks that each action and
defence is in the model and that the control removes the defence.

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Admit`: requests of two turns are admitted at once against the same org and person counters | `LockAllAccounts` | Lock only the team row; the org and person counters come from the pre-transaction snapshot | `HardCapAtEveryAdmission` |
| `Admit`: a request on a team with room goes over a person or org limit | `CheckAllAccounts` | Check only the payer (team) account's limit | `HardCapAtEveryAdmission` |
| `SetLimit`: an admin sets a limit mid-period while a cached limit is in use | `LimitReadInLock` | Read the limit outside the admission transaction (a limits cache), so a limit set mid-period is missed | `HardCapAtEveryAdmission` |
| `SetLimit`: an admin sets a limit on an account that had spend but no limit | `BookAllAccounts` | Book counters only on accounts that have a limit; a limit set mid-period then sees zero spend | `CountersMatchLedger`, `HardCapAtEveryAdmission` |
| `Settle`: usage arrives after the period rolled | `SettleInAdmissionPeriod` | Add late usage to the counters of the period it arrives in | `CountersMatchLedger` |

## Negative controls and witnesses

| Probe | Expected to break |
| --- | --- |
| Check only the payer (team) account's limit | `HardCapAtEveryAdmission` |
| Lock only the team row; the org and person counters come from the pre-transaction snapshot | `HardCapAtEveryAdmission` |
| Read the limit outside the admission transaction | `HardCapAtEveryAdmission` |
| Add late usage to the counters of the period it arrives in | `CountersMatchLedger` |
| Witness: usage settles after the period rolled | `Witness` |
| Witness: two requests of two turns in flight at once | `Witness` |
| Book counters only on accounts that have a limit | `CountersMatchLedger` |
| Same, with the counter index check set aside: the new person limit is overrun | `HardCapAtEveryAdmission` |
| Witness: a request is admitted under a person limit set mid-period | `Witness` |
| Witness: a person cap refuses while the team still has room | `Witness` |
