---
id: gateway-budget-exhausted
title: "A team turn the egress refused for budget ends as budgetExhausted"
kind: statechart
status: proposed
parent: gateway
summary: "The egress's refusal row is the one fact that a turn ran out of
  budget. The leader copies it onto that turn's own record, either as soon as it
  hears of it or when the turn settles failed, so the chat shows the budget line
  whatever the agent's own failure was, and never on another turn."
sources:
  - crates/nessa-model-egress/src/application/store.rs
  - crates/nessa-conversation/src/application/service/budget_refusals.rs
  - crates/nessa-projection/src/projection.rs
  - docs/design/logical-gateway/enterprise-contracts.md
diagramLinks: {}
model:
  spec: tla/services/gateway/BudgetExhausted.tla
  config: tla/services/gateway/BudgetExhausted.cfg
  steps:
    Start: "The next turn of the chat starts once every earlier one ended."
    Refuse: "The egress refuses one of the running turn's model requests for budget
      and writes the refusal row for that turn."
    Complete: "The turn finishes: an admin raised the limit and a retry went through."
    GiveUp: "The agent ends the turn failed after its own retries; the leader
      settles it and looks the turn up in the refusal rows."
    Notice: "The leader hears of a refusal row and records it on the turn it names."
    Stop: "The leader stops a running turn it recorded as refused."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-06T21:32:06.425Z
  config: tla/services/gateway/BudgetExhausted.cfg
  modelDigest: baa01892237c5fdda5e20251d8dca253887185fff7334f952b0409c3bc0dfe68
  states: 49
  held:
    - TypeOK
    - BudgetRefusedEndsExhausted
    - NoExhaustedWithoutRefusal
    - Witness
  broke: []
  unchecked: []
---
# A team turn the egress refused for budget ends as budgetExhausted

The egress refuses a model request that a cost limit has no room for: it
answers 403 `nessa_budget_exhausted` and writes a `budget_refusals` row keyed
by the store incarnation, the conversation and the turn. Both agents retry a
403 several times before they give up, and each gives up with its own
failure (Claude as a sign-in failure, Codex as a provider error). The leader
never reads that failure text.

```mermaid
stateDiagram-v2
    [*] --> Running: Start
    Running --> Refused: Refuse (egress row for this turn)
    Refused --> Marked: Notice (leader records the row on this turn)
    Refused --> Failed: GiveUp (settle looks the turn up: marked)
    Marked --> Failed: Stop / GiveUp
    Running --> Done: Complete
    Refused --> Done: Complete (limit raised, retry admitted)
    Failed --> [*]
    Done --> [*]
```

The chat shows `budgetExhausted` on a turn that ended failed and is marked.

## Rules

- `BudgetRefusedEndsExhausted`: a turn that ended failed with a refusal row
  is marked, whichever came first, the leader hearing of the row or the
  agent giving up.
- `NoExhaustedWithoutRefusal`: only a turn the egress refused is marked.

## Scenario

Two turns of one chat, run one after the other. Each can be refused, can
complete, or can fail on its own; the leader can hear of a refusal at any
time, including after the turn ended or while the next turn runs.

## Adversary actions

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `GiveUp`: the agent gives up before the leader hears of the refusal | `CheckAtSettle` | Mark a turn only when told of its refusal | `BudgetRefusedEndsExhausted` |
| `Notice`: the leader hears of a refusal late, while the next turn runs | `KeyByTurn` | Mark whichever turn is running when the refusal is read | `NoExhaustedWithoutRefusal` |

## Negative controls and witnesses

Each probe in `scripts/state-docs/probes/budget-exhausted.mjs` edits the
spec in memory.

| Probe | Expected to break |
| --- | --- |
| Mark a turn only when told of its refusal | `BudgetRefusedEndsExhausted` |
| Mark whichever turn is running when the refusal is read | `NoExhaustedWithoutRefusal` |
| Witness: a turn ends showing budgetExhausted | `Witness` |
| Witness: a refused turn completes after the limit is raised | `Witness` |
