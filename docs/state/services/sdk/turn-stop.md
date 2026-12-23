---
id: sdk-turn-stop
title: Stop one turn, wherever it is
kind: statechart
status: implemented
parent: sdk
summary: One call stops a turn that waits, is being prepared or runs. It says so
  when the turn has ended, and touches no other turn.
sources:
  - docs/state/tla/services/sdk/TurnStop.tla
  - design/features/agents/agent-api.md
  - crates/nessa-agent-engine/src/agent_execution/agents/stopping.rs
  - crates/nessa-agent-engine/src/agent_execution/agents/lifecycle.rs
  - crates/nessa-agent-engine/src/handles/turn.rs
  - crates/nessa-agent-engine/src/handles/queue.rs
diagramLinks: {}
model:
  spec: tla/services/sdk/TurnStop.tla
  config: tla/services/sdk/TurnStop.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-23T20:10:54.726Z
  config: tla/services/sdk/TurnStop.cfg
  modelDigest: a5ce87cb3a2fdcdfb3cfa6bb3387a68aaf775bf12dc0604a3cf177e42b1d1c5b
  states: 63
  held:
    - TypeOK
    - OkReachesTheTurn
    - NotRunningMeansEnded
    - StoppedBeforeMeansNeverGiven
    - UnsupportedTouchesNothing
    - OnlyAStopStops
  broke: []
  unchecked: []
---
# Stop one turn, wherever it is

`turn.stop()` ends one turn. The turn can wait behind others, be on its way to the
agent, or run. A caller cannot know which, and it can change while it asks. See the
[agent API plan](../../../../design/features/agents/agent-api.md).

nessa-conversation still asks each of these places by itself and tries again until one
answers. It uses this call once it moves to the handles.

## Who owns what

| Fact | Owner |
| --- | --- |
| Whether the turn waits | the queue |
| Whether the turn was selected, and a stop that reached it before the agent got it | the lifecycle |
| Whether the turn runs in the agent program | the agent program |
| How the turn ended | the turn's settlement |

## States and events

```mermaid
stateDiagram-v2
    [*] --> Waits
    Waits --> Ended: a stop takes it out
    Waits --> Selected: it is next
    Selected --> Marked: a stop reaches it
    Marked --> Ended: it is never given to the agent
    Selected --> Runs: the agent gets it
    Runs --> Asked: a stop asks the agent
    Runs --> Ended: it finishes
    Asked --> Ended: the agent stops, or the turn finished first
```

A close can end the turn in any of these states.

## What happens when two things meet

| First | Then | What holds |
| --- | --- | --- |
| the turn waits | a stop, while the queue selects it | one of the two wins; the stop then finds it as selected |
| the turn is selected | a stop, before it reaches the agent | the agent never gets it |
| the agent gets the turn | a stop | the agent is asked, or the call says it cannot stop one turn |
| the turn is just ending | a stop | the call says that it has ended |
| a stop was asked | the turn finishes first | it ends as it finished |
| a stop reached the turn | the turn fails before it sees that | what waits behind ends because of the failure, and is not recorded as stopped by a person |

A stopped turn ends as cancelled, also one that only waited. The turns behind it go on.

## Bounded rule model

[TurnStop.tla](../../tla/services/sdk/TurnStop.tla) follows one turn and one stop that
asks the queue, the lifecycle and the agent in this order, with the turn free to move,
finish or be closed between two questions.

| Rule | What it says |
| --- | --- |
| `OkReachesTheTurn` | After ok the turn has ended, is marked, or its agent was asked. |
| `NotRunningMeansEnded` | "Ended" is answered only for a turn that has ended. |
| `StoppedBeforeMeansNeverGiven` | A turn that was stopped without asking the agent is never given to it. |
| `UnsupportedTouchesNothing` | When the agent cannot stop one turn, nothing about the turn changes. |
| `OnlyAStopStops` | No turn ends as stopped unless a stop was called. |

The controls in `scripts/state-docs/probes/turn-stop.mjs` break each rule.

## What the model leaves out

Whether an agent that was asked obeys, and when. The code asks for `Ended` also when the
agent program has just finished with a turn that the engine still settles. Other turns are
not in the model; tests cover them. Messages sent into a running turn are in
[mid-turn input](mid-turn-input.md). A stop that reaches a selected or running turn is
saved without who asked: the domain lets only a stop of a waiting turn name a caller.
