---
id: sdk-agent-handles
title: Use and close a started agent
kind: statechart
status: proposed
parent: sdk
summary: A started agent takes turns until its first close. A close either waits
  for the turns already taken or cuts them, answers once, and says what it
  released and what it could not.
sources:
  - docs/state/tla/services/sdk/AgentHandles.tla
  - design/features/agents/agent-api.md
  - crates/nessa-agent-engine/src/agent_execution/agents/agent.rs
  - crates/nessa-agent-engine/src/agent_execution/agents/lifecycle.rs
  - crates/nessa-agent-engine/src/agent_execution/agents/closing.rs
diagramLinks: {}
model:
  spec: tla/services/sdk/AgentHandles.tla
  config: tla/services/sdk/AgentHandles.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-23T16:49:39.864Z
  config: tla/services/sdk/AgentHandles.cfg
  modelDigest: 72b77160cfb2e6ece07f93cac864f7fcd16a02bd5df20ceb733e7698ab88bb34
  states: 863
  held:
    - TypeOK
    - ClosedHoldsNoWork
    - DrainingTakesNothingNew
    - OnlyAnAskedCloseCuts
    - FirstCauseStays
    - ReleasedIsTrue
    - CloseCanFinish
    - IdleCloseAnswers
    - CutCloseAnswers
  broke: []
  unchecked: []
---
# Use and close a started agent

A program that embeds the SDK holds an `Agent` and gets everything else from
it: turns, the queue, reviews, settings and recovery. This page says what those
handles may do as the agent closes. The target API is in the
[agent API plan](../../../../design/features/agents/agent-api.md).
[Starting and dropping an agent](agent-start-and-drop.md),
[sending one message](agent-send.md) and
[reading a turn's events](turn-events.md) have their own pages.

## Who owns what

| Fact | Owner | How a handle reads it |
| --- | --- | --- |
| Whether new work is taken, and why not | the agent's one lifecycle (`lifecycle.rs`) | asks it on every call and keeps no copy |
| The turns taken and where each stands | the scheduler | by turn id |
| Whether the agent program was released | the cleanup report | through the close report |
| Whether the close was recorded | the session's evidence | through the close report |
| Why the agent closed | the first close to end its work | written once |

A handle is a reference to the agent plus, for a turn, an id. It has no state of
its own to fall out of step with the lifecycle.

## States and events

```mermaid
stateDiagram-v2
    [*] --> Open
    Open --> Draining: close when idle
    Open --> Closing: close now or for restart (cuts live turns)
    Open --> Stuck: the program died and recovery failed
    Draining --> Closing: last taken turn ended
    Draining --> Closing: close now or for restart (cuts live turns)
    Draining --> Closing: the program died and recovery failed
    Closing --> Closed: program released and close recorded
    Closing --> Stuck: release or record failed (waiting closes answer Kept)
    Stuck --> Closing: close again retries only what is left
    Closed --> [*]
```

`Draining` is `draining` in the lifecycle's one `State`: it stays set while the
program is restarted, and the stop that ends it answers everyone waiting. `Stuck` covers two
of today's: a cleanup that did not finish (`awaits_close`), and a program that
could not be started again.

## What each handle answers

A new message is refused with `Closed` once somebody asked for a close. When a
failure ended the agent instead, it answers `NotReady` with that failure, also
after its cleanup finished, so a caller can still tell a sign-in from a program
that exited. It keeps that answer when somebody closes it later: the first cause
stays. A message whose id is already saved is answered from its history.

| Call | Open | Draining | Closing or Stuck | Closed |
| --- | --- | --- | --- | --- |
| `send`, `steer` | taken | `Closed` | `Closed`, or `NotReady` with the failure | the same |
| `turn.next`, `turn.result` | events, then the result | the same | the same | what is left, then the result |
| `turn.stop` | stops that turn | stops that turn | the turn has already ended | the turn has already ended |
| `queue().list` | the queue | the queue | empty | empty |
| `queue().reorder`, `remove` | done | done | `Closed` | `Closed` |
| `reviews()` changes | delivered | delivered | `NotWaiting` | `NotWaiting` |
| `settings()` reads | the value | the value | the last value | the last value |
| `settings()` changes, `recovery()` | done | `Closed` | `Closed`, or `NotReady` with the failure | the same |
| `state()` | `Ready`, `Recovering` or `Starting` | `Closing` | `Closing`, or `NeedsClose` after a failure that nobody closed | `Closed` |
| `close` | begins | joins, or cuts if asked to | joins or retries | the same report again |

A turn a restart close cut leaves its work owed. A new agent on the same session
lists it under `recovery()`.

## What happens when two things meet

| First | Then | What holds |
| --- | --- | --- |
| close when idle | a send | the send is refused; nothing is saved |
| a send is taken, saved or not yet | close when idle | the turn finishes before the agent closes |
| close when idle | its caller stops waiting | the close goes on |
| close when idle | close now | live turns are cut with the second close's cause; both calls answer |
| close now | any other close | the turns keep the first cause; both calls get one report |
| a review waits | close when idle | the review can still be answered; the close waits for it |
| the program dies | close when idle | the running turn fails, the turns queued behind it end and stay owed, and the close goes on; one taken while the program is being replaced runs after recovery, or ends if recovery fails |
| a turn was queued before the program was started | close when idle | the close waits for that start, for a close that cuts, or until nobody holds the agent, which ends the turn |
| cleanup fails | the close call | it answers with what is left; it never waits for a retry |

Close when idle has no time limit of its own. A caller that wants one closes
again with `Close::Now`.

## Bounded rule model

[AgentHandles.tla](../../tla/services/sdk/AgentHandles.tla) follows two turns,
one waiting close, one cutting close, the program dying at any point, and
cleanup that fails in its release or its record.

| Rule | What it says |
| --- | --- |
| `ClosedHoldsNoWork` | Once closing has begun, no turn is queued, running or in review. |
| `DrainingTakesNothingNew` | While a waiting close drains, only turns taken before it remain. |
| `OnlyAnAskedCloseCuts` | Only a close that asked to cut ends a turn early. |
| `FirstCauseStays` | A cut turn carries the cause of the close that cut it. |
| `ReleasedIsTrue` | A close says released only when the program is gone and the close is recorded. |
| `CloseCanFinish` | A close that waits always has a step left that can end it. |
| `IdleCloseAnswers` | A waiting close answers, if the program ends its turns and someone answers its reviews. |
| `CutCloseAnswers` | A cutting close always answers. |

The controls in `scripts/state-docs/probes/agent-handles.mjs` break each rule
that a single state can break. `IdleCloseAnswers` and `CutCloseAnswers` are promises about
whole runs; the checker cannot name one that breaks, so the "can" rules above
them carry the controls.

## What the model leaves out

Starting, dropping handles, events, and what one message became are the other
three pages. More than two turns, two closes of the same kind, reordering the
queue, steering, and subagents are left out. A save that fails or never
answers is on the [send page](agent-send.md). Every kind of cleanup failure is
one step. The model proves the design; the engine's tests must show the code
follows it.
