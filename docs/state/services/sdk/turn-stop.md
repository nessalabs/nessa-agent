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
  date: 2026-12-24T21:52:42.037Z
  config: tla/services/sdk/TurnStop.cfg
  modelDigest: 2c474701514cc6be59ac6a507fc266b88408a61f6b68bf6759c96842b9ea1238
  states: 1632
  held:
    - TypeOK
    - OkReachesTheTurn
    - OkIsNeverOwed
    - EndedMeansEnded
    - StoppedBeforeMeansNeverGiven
    - RefusedTouchesNothing
    - ClosedMeansClosing
    - OnlyAStopStops
  broke: []
  unchecked: []
---
# Stop one turn, wherever it is

`turn.stop()` ends one turn. The turn can wait behind others, be on its way to the
agent, or run. A caller cannot know which, and it can change while it asks. See the
[agent API plan](../../../../design/features/agents/agent-api.md).

nessa-conversation still asks each of these places by itself, in
`sending/mutation.rs`, `sending/turn_outcomes.rs` and `sharing/shared_use.rs`. They use
this call once they move to the handles.

## Who owns what

| Fact | Owner |
| --- | --- |
| Whether the turn waits | the queue |
| Whether the turn was selected, runs or is being settled, and which stop reached it first | the lifecycle, in one look under its lock |
| Whether the turn runs in the agent program | the agent program |
| Which stops the agent program was asked for and did not refuse | the lifecycle |
| How the turn ended, and who stopped it | one step of the turn's settlement, also after a panic. A turn the agent never got, or that ended as cancelled, ended by its first stop. Otherwise its outcome counts, and a stop ends it only when there is none |

## States and events

```mermaid
stateDiagram-v2
    [*] --> Waits
    Waits --> Ended: a stop takes it out
    Waits --> Selected: it is next
    Selected --> Marked: a stop reaches it
    Marked --> Ended: it is never given to the agent
    Selected --> Runs: the agent gets it
    Selected --> Settling: getting ready fails
    Runs --> Asked: a stop asks the agent
    Runs --> Settling: it finishes
    Asked --> Settling: the agent stops, or the turn finished first
    Runs --> Settling: the agent dies
    Settling --> Ended: its ending is saved
```

A close can end the turn in any of these states. Whether the session still owes it then
depends on what came first.

## What happens when two things meet

| First | Then | What holds |
| --- | --- | --- |
| the turn waits | a stop, while the queue selects it | one of the two wins; the stop then finds it as selected |
| the turn is selected | a stop, before it reaches the agent | the agent never gets it, and hooks that did not run yet do not |
| the agent gets the turn | a stop | the agent is asked, or the call says it cannot stop one turn |
| the turn is just ending | a stop | the call waits for that. It says that the turn has ended, or, when the turn would go on, declines it. An agent that refuses the stop just before its turn ends makes the call say so |
| a stop was asked | the turn finishes first | it ends as it finished |
| a close cuts the turn | a stop | the call says that the agent is closing, and a close for a restart leaves the turn owed |
| a stop reached the turn | a close, or the agent dies | the turn is recorded as stopped, and is not owed |
| the agent refused the stop | a close | the turn is owed as if nobody had asked |
| a stop reached the turn | the turn fails before it sees that | what waits behind ends because of the failure, and is not recorded as stopped by a person |
| two stops ask the agent, and it refuses one | a close | the other stop stands, and the turn is not owed |
| a close came while the agent was asked, and the agent then refuses | a second stop, and the agent dies | the turn is recorded as stopped, because the second stop was told so |
| the turn finished although it was asked to stop | a hook or a save fails | it ends as it finished |
| two stops ask the agent | a close, and then the agent answers the second one first | the turn names the stop that came first |
| a stop reached the turn | saving the turn panics | the turn is recorded as stopped by that person, and is not owed |
| a stop, between the last look at it and the handoff | the handoff refuses the turn | the turn ends as cancelled, and what waits behind it goes on |
| another message is being saved | a stop of a turn that is selected or runs | the agent is told at once. The answer waits, because the stop is saved after that message |

A stopped turn ends as cancelled, also one that only waited, and its record names who
stopped it. The turns behind it go on.

## Bounded rule model

[TurnStop.tla](../../tla/services/sdk/TurnStop.tla) follows one turn and two stops.
Each stop looks at the lifecycle, tries the queue and looks again. The turn is free to move, fail,
finish or be closed between these steps.

| Rule | What it says |
| --- | --- |
| `OkReachesTheTurn` | After ok the turn is over, is marked, or its agent was asked. |
| `OkIsNeverOwed` | After ok no close, failure or lost agent leaves the turn owed. |
| `EndedMeansEnded` | "Ended" is answered only for a turn whose outcome is known. |
| `StoppedBeforeMeansNeverGiven` | A turn that was stopped without asking the agent is never given to it. |
| `RefusedTouchesNothing` | When the agent is closing, cannot stop one turn or refuses, the stop leaves nothing of its own behind. |
| `ClosedMeansClosing` | "Closed" is answered only when a close came first. |
| `OnlyAStopStops` | No turn ends as stopped unless a stop was called. |

The controls in `scripts/state-docs/probes/turn-stop.mjs` break each rule.

## What the model leaves out

Every stop is saved before it answers ok. When the store refuses it, the call says
`Unrecorded`: the turn ends, and after a crash it can be owed. What a stop does to a turn
that was cut and can go on, and what a crash leaves, is in
[One message through every run](turn-goes-on.md).

Whether an agent that was asked obeys, and when. An agent program that Nessa runs and that
does not end the turn within the shutdown grace is closed, which ends it
([mid-turn input](mid-turn-input.md), rule 5). Other turns are not in the model; tests
cover them. The model does not tell who stopped the turn when several people did, and
a panic is the same step as an agent that dies; tests cover both. Messages sent into a running turn are in [mid-turn input](mid-turn-input.md).
