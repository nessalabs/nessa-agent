---
id: sdk-agent-start-and-drop
title: Start an agent and let its handles go
kind: statechart
status: proposed
parent: sdk
summary: Start answers with a usable agent or with what it could not release.
  Dropping the last handle lets taken work finish, then releases the agent.
sources:
  - docs/state/tla/services/sdk/AgentStartAndDrop.tla
  - design/features/agents/agent-api.md
  - crates/nessa-sdk/src/application/agent_execution/agents/agent.rs
  - crates/nessa-sdk/src/application/agent_execution/agents/lifecycle.rs
diagramLinks: {}
model:
  spec: tla/services/sdk/AgentStartAndDrop.tla
  config: tla/services/sdk/AgentStartAndDrop.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-23T08:05:14.237Z
  config: tla/services/sdk/AgentStartAndDrop.cfg
  modelDigest: 235471142fddd921d5dc6d4175854b9d3b569cc2975601034ad0e3f7d4a53024
  states: 77
  held:
    - TypeOK
    - OkMeansUsable
    - FailedStartSaysWhatIsLeft
    - ClosedLeavesNothing
    - WorkKeepsTheAgent
    - LeavingCutsNothing
    - StartCanAnswer
    - LeftAgentCanGo
    - StartAnswers
    - LeftAgentGoes
  broke: []
  unchecked: []
---
# Start an agent and let its handles go

`start()` is one call for what is three today: prepare, authorize and attach.
It answers once the agent program can take a turn. Dropping is not closing: it
never blocks, never cuts a turn, and reports to nobody. See the
[agent API plan](../../../../design/features/agents/agent-api.md).

## Who owns what

| Fact | Owner |
| --- | --- |
| Whether the agent program runs | the attachment in the agent's lifecycle |
| Whether anyone still holds a handle | the count of `Agent` and `Turn` handles, and a waiting `start()` |
| What a failed start left behind | the cleanup report carried by `StartError` |

The queue runner's own reference is not a handle. Counting it would keep an
abandoned agent alive for ever.

## States and events

```mermaid
stateDiagram-v2
    [*] --> Starting
    Starting --> Open: the program can take a turn (start answers)
    Starting --> Closing: any step failed, or its time ran out
    Open --> Closing: no handle is left and no turn is live
    Closing --> Closed: program released and close recorded
    Closing --> Stuck: release or record failed
    Stuck --> Closing: a held handle retries
    Closed --> [*]
```

## What happens when two things meet

| First | Then | What holds |
| --- | --- | --- |
| `start()` runs | its caller stops waiting | the start finishes, then the unheld agent closes |
| a start step fails | the program is already running | the program is released first; then `StartError` answers |
| that release fails | | `StartError` says what is left and that the outcome is unknown |
| a turn runs | the last handle is dropped | the turn finishes, then the agent closes |
| a review waits | the last handle is dropped | the review is declined and the turn goes on |
| a review arrives | after the last handle was dropped | the same |

Declining is needed because a review may have no deadline, and after the last
handle is gone nobody can answer it. The decline is recorded with that reason.

## Bounded rule model

[AgentStartAndDrop.tla](../../tla/services/sdk/AgentStartAndDrop.tla) follows one
start, one turn, a caller that may leave at any point, and a cleanup that may fail.

| Rule | What it says |
| --- | --- |
| `OkMeansUsable` | A start that answered ok had a running program. |
| `FailedStartSaysWhatIsLeft` | If the program outlives a failed start, the agent still owns it. |
| `ClosedLeavesNothing` | A closed agent has no program running and its close is recorded. |
| `WorkKeepsTheAgent` | The agent stays open while a turn is live. |
| `LeavingCutsNothing` | Dropping handles never cuts a turn. |
| `StartCanAnswer` | A start that waits is still starting or cleaning up. |
| `LeftAgentCanGo` | An open agent nobody holds always has a step left that ends it. |
| `StartAnswers` | Start always answers. |
| `LeftAgentGoes` | An agent nobody holds ends closed, or stuck with its failure logged. |

The controls in `scripts/state-docs/probes/agent-start-and-drop.mjs` break each rule
that a single state can break. `StartAnswers` and `LeftAgentGoes` are promises about
whole runs; the checker cannot name one that breaks, so the "can" rules above
them carry the controls.

## What the model leaves out

An asked-for close, the program dying during a turn, and more than one turn are
in [Use and close a started agent](agent-handles.md). The end of the whole
process is there too: what it leaves is recovered from the saved session.
