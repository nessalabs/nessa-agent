---
id: sdk-turn-progress
title: Show how long a turn has run and how far its plan has got
kind: statechart
status: implemented
parent: sdk
summary: A conversation's list row says whether a turn runs, since when, and how
  far the running agent is through its own plan. The scheduler's Running edge
  owns the start time, the session snapshot owns the plan, and one snapshot read
  fills the row.
sources:
  - docs/state/tla/services/sdk/TurnProgress.tla
  - crates/nessa-sdk/src/application/agent_execution/sessions/manager.rs
  - crates/nessa-sdk/src/infrastructure/acp/executions/worker.rs
  - crates/nessa-conversation/src/application/service.rs
  - protocol/product/v1.json
  - src/desktop/issues/ui/issue-detail.tsx
diagramLinks: {}
model:
  spec: tla/services/sdk/TurnProgress.tla
  config: tla/services/sdk/TurnProgress.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-01T07:27:05.217Z
  config: tla/services/sdk/TurnProgress.cfg
  modelDigest: 70b19d3b7cf54aaa1915cf6188daa9fad04d7e7a0915ca29106720d60e696436
  states: 585
  held:
    - TypeOK
    - SinceIffRunning
    - SinceIsThisTurn
    - PlanIsThisTurn
    - HeldPlanIsCurrent
  broke: []
  unchecked: []
---
# Show how long a turn has run and how far its plan has got

A task page shows the lead's run time ("3m 16s") while it works, and each
helper's progress through its own plan ("2/4" and a small bar). Both are facts
about a turn, so both come from the gateway, never from a guess in the window.

## Who owns what

| Fact | Owner | How the row reads it |
| --- | --- | --- |
| Whether a turn runs | the scheduler's Queued to Running edge | the newest scheduling edge of the conversation |
| When it started running | the same edge, stamped with the session's commit clock as it is recorded | `runningSinceMs`, present only while `running` |
| The agent's plan progress | the newest plan update the agent sent for the turn now held | `plan` (completed, in progress, total) |
| The gateway's clock at the read | the list read | `serverNowMs`, used to move the start onto the window's clock |

The start time and `running` come from one edge, so the row can never say a
turn runs without a start, or carry a start once it has settled. A plan
update names its execution: one that arrives after its turn stopped, or after
a newer turn was admitted, is dropped, and a new turn starts with no plan.

## States and events

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Queued: admit (plan cleared)
    Queued --> Running: dispatch (start stamped)
    Running --> Running: plan update of this turn (replaces the plan)
    Running --> Idle: finish (start no longer shown)
    Idle --> Idle: late plan of an older turn (dropped)
```

## Bounded rule model

[TurnProgress.tla](../../tla/services/sdk/TurnProgress.tla) numbers turns and
stamps each fact with its turn's number. `Read` is the list read: it fills the
whole row from one snapshot. Plan updates can be in flight across a finish, a
new admit and a gateway restart.

| Rule | What it says |
| --- | --- |
| `SinceIffRunning` | A row has a start time exactly when it says a turn runs. |
| `SinceIsThisTurn` | The start time is the running turn's own. |
| `PlanIsThisTurn` | A row's plan belongs to the turn it describes. |
| `HeldPlanIsCurrent` | The held plan is never an older turn's. |

The probes in `scripts/state-docs/probes/turn-progress.mjs` weaken one step at
a time (keep the start after finish, skip the stamp, keep the plan across an
admit, apply a late plan) and each is caught.

## Scale

A plan is held as three counts, capped at 256 steps, not the steps' text. An
empty plan is the agent clearing its plan: the row then has no plan, never a
zero-step one and never the plan before it. The
row changes only when a count changes, and the list subscription sends a frame
only when a row changes; `serverNowMs` is left out of that comparison.
