---
id: gateway-budget-exhausted
title: "A team turn the egress refused for budget ends as budgetExhausted"
kind: statechart
status: proposed
parent: gateway
summary: "The egress's refusal row is the one fact that a turn ran out of
  budget. Before it answers the agent, the egress tells the leader, which
  records the refusal on that turn's own record, so the chat shows the budget
  line whatever the agent's own failure was, and never on another turn."
sources:
  - crates/nessa-model-egress/src/application/store.rs
  - crates/nessa-conversation/src/application/service/sending/turn_outcomes.rs
  - crates/nessa-model-egress/src/application/proxy.rs
  - crates/nessa-projection/src/projection.rs
  - docs/design/logical-gateway/enterprise-contracts.md
diagramLinks: {}
model:
  spec: tla/services/gateway/BudgetExhausted.tla
  config: tla/services/gateway/BudgetExhausted.cfg
  steps:
    Start: "The next turn of the chat starts once every earlier one ended."
    Refuse: "The egress refuses one of the running turn's model requests for budget,
      writes the refusal row for that turn and tells the leader, which records
      it on that turn before the egress answers the agent."
    Complete: "The turn finishes: an admin raised the limit and a retry went through."
    GiveUp: "The agent ends the turn failed after its own retries."
    Notice: "The leader hears of a refusal row late (a retry tells it again) and
      records it on the turn the row names."
    Stop: "The leader stops a running turn it recorded as refused."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-06T22:08:19.318Z
  config: tla/services/gateway/BudgetExhausted.cfg
  modelDigest: 185e82f55761a192a0cb26d36194fd98b56a6d3a02ad0b2a7d783d02d8e8d0a7
  states: 43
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
    Running --> Marked: Refuse (egress row, leader records it, then 403)
    Marked --> Failed: Stop / GiveUp
    Running --> Done: Complete
    Marked --> Done: Complete (limit raised, retry admitted)
    Failed --> [*]
    Done --> [*]
```

The chat shows `budgetExhausted` on a turn that ended failed or stopped and is
marked. The egress waits at most five seconds for the leader; past that it
answers anyway, and the agent's retry tells the leader again (the record is
idempotent for the same refusal).

## Rules

- `BudgetRefusedEndsExhausted`: a turn that ended failed with a refusal row
  is marked, because the refusal is on the turn before the agent can hear of it.
- `NoExhaustedWithoutRefusal`: only a turn the egress refused is marked.

## Scenario

Two turns of one chat, run one after the other. Each can be refused, can
complete, or can fail on its own; the leader can hear of a refusal at any
time, including after the turn ended or while the next turn runs.

## Adversary actions

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `GiveUp`: the agent gives up before the leader hears of the refusal | `RecordBeforeAnswer` | Answer the agent before recording the refusal on the turn | `BudgetRefusedEndsExhausted` |
| `Notice`: the leader hears of a refusal late, while the next turn runs | `KeyByTurn` | Mark whichever turn is running when the refusal is read | `NoExhaustedWithoutRefusal` |

## Negative controls and witnesses

Each probe in `scripts/state-docs/probes/budget-exhausted.mjs` edits the
spec in memory.

| Probe | Expected to break |
| --- | --- |
| Answer the agent before recording the refusal on the turn | `BudgetRefusedEndsExhausted` |
| Mark whichever turn is running when the refusal is read | `NoExhaustedWithoutRefusal` |
| Witness: a turn ends showing budgetExhausted | `Witness` |
| Witness: a refused turn completes after the limit is raised | `Witness` |
