---
id: gateway-egress-ledger-hold
title: "One egress process holds the ledger, and every permit ends once"
kind: statechart
status: proposed
parent: gateway
summary: "The egress ledger's single-holder lease: only the process that holds a
  live hold admits, settles or reconciles, a successor forfeits what an earlier
  process left open, and a process whose hold ran out stops instead of taking it
  back."
sources:
  - crates/nessa-model-egress/src/infrastructure/ledger_sql.rs
  - crates/nessa-model-egress/src/application/proxy.rs
  - crates/nessa-server/src/composition/egress.rs
  - docs/design/logical-gateway/enterprise-contracts.md
diagramLinks: {}
model:
  spec: tla/services/gateway/EgressLedgerHold.tla
  config: tla/services/gateway/EgressLedgerHold.cfg
  steps:
    Start: "An egress process starts with a fresh holder id."
    TakeHold: "The process takes the hold, which is free or ran out."
    Reconcile: "The new holder forfeits every permit another process left open, then
      serves."
    Admit: "A request takes a permit, checking the hold in the same transaction."
    AdmitLost: "The admit commits but its answer is lost; the process writes a
      refused row for that request id."
    Settle: "The request's row is written; the store refuses it when this process no
      longer holds a live hold."
    Expire: "Time passes without a renewal and the hold runs out."
    Renew: "The process renews; finding its own hold ran out, it stops."
    LoseHold: "The process finds another process holds the ledger and stops."
    Crash: "The process dies with requests in flight."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-05T08:49:29.836Z
  config: tla/services/gateway/EgressLedgerHold.cfg
  modelDigest: 4f47beb11a8124202652e1291c7bef1132196ba68cf1eefdd6c3b95c0abd3e41
  states: 1027
  held:
    - TypeOK
    - OneEndPerPermit
    - NoOrphanUnderLiveHold
    - Witness
  broke: []
  unchecked: []
---
# One egress process holds the ledger, and every permit ends once

`nessa egress serve` reserves budget with a permit before it forwards a model
request and ends the permit with one ledger row: `settled` with the measured
cost, or `forfeit` at the reservation. A process can die or stall between the
two. This model follows the permits and the single `egress_holder` row that
says which process may write. The gateway's in-process egress runs in terms:
each term has a holder id of its own and is one process of this model, so a
gateway whose hold ran out while the computer slept ends the term and starts
the next one.

```mermaid
stateDiagram-v2
    [*] --> Waiting: Start
    Waiting --> Holding: TakeHold (free or ran out)
    Holding --> Serving: Reconcile (forfeit others' open permits)
    Serving --> Serving: Admit / Settle (hold checked in the transaction)
    Serving --> Stopped: Renew finds its hold ran out
    Serving --> Stopped: LoseHold (another process holds)
    Serving --> Stopped: Crash
    Stopped --> [*]
```

A permit is `open` from `Admit` until one row ends it. Its own process ends
it with `Settle` while it holds a live hold; otherwise the next holder's
`Reconcile` ends it with `forfeit`.

## Rules

- `OneEndPerPermit`: every permit is ended by at most one row.
- `NoOrphanUnderLiveHold`: while a process holds a live hold, every open
  permit it owns is one it can still settle. In the code every admitted
  permit is held by a guard that writes its row when the request's work ends
  any way other than a settle (a refusal, a panic, a lost admit answer). A permit whose row the store
  refused is therefore never stuck behind a holder that will not reconcile it.

## Scenario

Two processes (the first and its successor) and two permits. Time is abstract:
`Expire` can happen at any step, so a stalled renewal, a slow store and a
paused process are all covered.

## Adversary actions

Each row is an action of the model that the design text gives an adversary
or a fault, the defence that stops it, and the negative control that removes
that defence and must break the named rule.
`scripts/state-docs/adversary-actions.test.mjs` checks that each action and
defence is in the model and that the control removes the defence.

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Reconcile`: a successor takes a hold that ran out while the old process still has requests in flight | `Fence` | Admit, settle and reconcile without checking the hold | `OneEndPerPermit` |
| `Expire`: the hold runs out while the process's settles are refused, and it renews later | `NoRetake` | Take a lapsed own hold back and keep serving | `NoOrphanUnderLiveHold` |
| `AdmitLost`: the store commits an admit but the answer is lost | `SettleLostAdmit` | Write no row after an admit whose answer was lost | `NoOrphanUnderLiveHold` |

## Negative controls and witnesses

Each probe in `scripts/state-docs/probes/egress-ledger-hold.mjs` edits the
spec in memory: it turns one defence off, or puts a claim the model must be
able to break into the `Witness` slot.

| Probe | Expected to break |
| --- | --- |
| Admit, settle and reconcile without checking the hold | `OneEndPerPermit` |
| Take a lapsed own hold back and keep serving | `NoOrphanUnderLiveHold` |
| Write no row after an admit whose answer was lost | `NoOrphanUnderLiveHold` |
| Witness: a successor forfeits a permit an earlier process admitted | `Witness` |
| Witness: a permit settles | `Witness` |
