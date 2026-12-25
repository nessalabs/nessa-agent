---
id: gateway-model-egress-budget
title: "One ledger row per model request, spend within a stated bound"
kind: statechart
status: proposed
parent: gateway
summary: "The egress model's ledger and budget: each upstream request gets
  exactly one row keyed by the proxy's own request id, and spend stays within
  Limit plus one excess per open permit when a request can cost more than its
  reservation."
sources:
  - docs/state/tla/services/gateway/ModelEgress.tla
  - docs/adr/todo/1705-logical-gateway-per-organization.md
  - crates/nessa-conversation/src/application/service/sending/turn_origins.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/ModelEgressBudget.tla
  config: tla/services/gateway/ModelEgressBudget.cfg
  steps:
    StartTurn: "The leader starts a turn and fixes its payer in the turn record."
    Adopt: "After a leader change the new leader adopts an interrupted turn."
    EndTurn: "The turn ends and its token is revoked at the proxy."
    Acquire: "A new leader takes the lease at epoch 2."
    RefreshCache: "The proxy refreshes its cached epoch from the lease store."
    Kill: "The runner kills the processes of an ended run."
    ChangeProfile: "The team key is set or removed."
    Forward: "A request reaches the proxy, which checks the token, takes a permit
      and forwards it."
    Settle: "The provider's usage arrives and the proxy writes the ledger row."
    Lose: "No usage arrives; the permit is forfeit and the row carries the
      reservation."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T12:00:03.680Z
  config: tla/services/gateway/ModelEgressBudget.cfg
  modelDigest: 7196dc40dbebb94a005790bf037cc5b43546850b9a81943bb025ccae514be7b5
  states: 1736
  held:
    - TypeOK
    - OneRowPerReservedForward
    - BudgetBound
    - Witness
  broke: []
  unchecked: []
---
# One ledger row per model request, spend within a stated bound

The egress model's ledger and budget: each upstream request gets exactly one row keyed by the proxy's own request id, and spend stays within Limit plus one excess per open permit when a request can cost more than its reservation.

[ModelEgressBudget.tla](../../tla/services/gateway/ModelEgressBudget.tla) is a copy of [ModelEgress.tla](../../tla/services/gateway/ModelEgress.tla) that differs only in its MODULE line (a page links one spec, and `scripts/state-docs/model-copies.test.mjs` keeps the two equal). The design and its contracts are on [Send a turn's model requests through the cell's egress proxy](model-egress.md).

## Scenarios

- `ledger`: One person, one turn (adoptable after one leader change), two forwards, costs 1 or 2 within a reservation of 2. Ledger keys include the turn, so rows of different turns never meet, and two forwards in one turn cover every key collision.
- `excess`: The ledger scope with requests that can cost 3 against a reservation of 2 (`Cmax = W + 1`), so the reservation is not a true worst case and `OneRowPerForward` is not checked.
- `twopermits`: The ledger scope with `Limit = 4`, so two permits can be open at once, requests that can cost 3, and no leader change (budget admission does not read the epoch).

## Adversary actions

Each row is an action of the model that the design text gives an adversary
or a fault, the defence that stops it, and the negative control that removes
that defence and must break the named rule.
`scripts/state-docs/adversary-actions.test.mjs` checks that each action and
defence is in the model and that the control removes the defence.

The payer and token adversary actions are on [model-egress.md](model-egress.md).

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Forward`: the agent sends retries under one request id | `LedgerKey` | Key the ledger by the agent's own request id | `OneRowPerReservedForward` |
| `Forward`: several requests of one turn are in flight at once | `Admission` | Admit while settled spend is under the limit, with no reservation | `BudgetBound` |
| `Settle`: usage arrives after the turn ended or the epoch moved | `KeepLateUsage` | Drop usage that arrives after the turn ended or the epoch moved | `OneRowPerReservedForward`, `BudgetBound` |
| `Lose`: the stream is cut and no usage ever arrives | `LostKeepsPermit` | Free the permit of a forward with no usage and write no row | `OneRowPerReservedForward`, `BudgetBound` |
| `Settle`: the provider bills a cache write | `CountCacheWrite` | Leave the cache-write part out of the ledger | `OneRowPerReservedForward`, `BudgetBound` |

## Negative controls and witnesses

Each probe in `scripts/state-docs/probes/model-egress.mjs` edits the spec in memory: it turns one
defence definition off, or puts a claim the model must be able to break into
the `Witness` slot (a witness shows a hard interleaving is reached, so the
invariants are not vacuous). Every probe narrows `ControlScope` to its
scenario; one whose counterexample needs only part of that scenario narrows it
further, so the rules it does not break are still checked under the 2,000-state
cap. The narrowing is named in the probe.

| Scenario | Probe | Expected to break |
| --- | --- | --- |
| `ledger` | Key the ledger by (conversation, turn), with no request id | `OneRowPerReservedForward` |
| `ledger` | Key the ledger by the agent's own request id | `OneRowPerReservedForward` |
| `ledger` | Settle the permit with the counted input when the request is sent | `BudgetBound`, `OneRowPerReservedForward` |
| `ledger` | Admit while settled spend is under the limit, with no reservation | `BudgetBound` |
| `ledger` | Leave the cache-write part out of the ledger | `OneRowPerReservedForward`, `BudgetBound` |
| `ledger` | Drop usage that arrives after the turn ended or the epoch moved | `OneRowPerReservedForward`, `BudgetBound` |
| `ledger` | Free the permit of a forward with no usage and write no row | `OneRowPerReservedForward`, `BudgetBound` |
| `ledger` | Witness: usage settles after its turn ended | `Witness` |
| `ledger` | Witness: an account reaches its limit | `Witness` |
| `excess` | Finding: spend passes the limit when a request costs more than its reservation | `Witness` |
| `excess` | Finding: a lost forward's row of W is not an upper bound | `Witness` |
| `excess` | Witness: spend reaches the bound with one permit | `Witness` |
| `twopermits` | Witness: spend reaches the bound with two permits open | `Witness` |
