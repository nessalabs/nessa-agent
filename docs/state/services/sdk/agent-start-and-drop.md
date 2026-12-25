---
id: sdk-agent-start-and-drop
title: Start an agent and let its handles go
kind: statechart
status: implemented
parent: sdk
summary: Opening gives an agent that takes messages before its program runs.
  Start answers with a usable agent or with one that can still be closed.
  Dropping the last handle lets taken work finish, then releases the agent.
sources:
  - docs/state/tla/services/sdk/AgentStartAndDrop.tla
  - design/features/agents/agent-api.md
  - crates/nessa-agent-engine/src/agent_execution/agents/agent.rs
  - crates/nessa-agent-engine/src/agent_execution/agents/lifecycle.rs
  - crates/nessa-agent-engine/src/handles/agent.rs
  - crates/nessa-agent-engine/src/handles/dropping.rs
  - crates/nessa-sdk/src/builder.rs
diagramLinks: {}
model:
  spec: tla/services/sdk/AgentStartAndDrop.tla
  config: tla/services/sdk/AgentStartAndDrop.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-24T20:31:25.225Z
  config: tla/services/sdk/AgentStartAndDrop.cfg
  modelDigest: dad300340efe607a420cad09d31c5a287d6baaaa4a2b1447996ea2e3d92dc4f0
  states: 151
  held:
    - TypeOK
    - OkMeansUsable
    - FailedStartSaysWhatIsLeft
    - FailedStartCanBeEnded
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

Two calls replace today's three. `builder.open()` opens the session and returns
an `Agent` with no program yet: it can queue messages, be closed, and be used by
a host that has its own work to do first, such as issuing a lease.
`agent.start()` starts the program and answers once it can take a turn.
`builder.start()` is both, for a program that needs nothing in between.
`agent.start_after(ready)` is for a host that has to make something ready first, such as a
download: the agent is `Starting` at once, and its program starts when `ready` has ended.

Dropping is not closing: it never blocks, never cuts a turn, and reports to
nobody. See the
[agent API plan](../../../../design/features/agents/agent-api.md).

Nothing says how the end of a dropped agent went, except a line in the log when it
failed, and it needs the runtime that opened the agent. So a program that ends, or
that wants to know, has to close.

## Who owns what

| Fact | Owner |
| --- | --- |
| Whether the agent program runs | the attachment in the agent's lifecycle |
| Whether anyone is left who can answer a review | the count of `Agent`s and their views |
| What a failed start left behind | the `Agent` that `StartError::Left` carries |

The queue runner's own reference does not count, or an abandoned agent would live
for ever. A `Turn` does not count either: it cannot answer a review, so a program
that kept only its `Turn` would wait on that review for ever. The turn still
finishes, and the `Turn` still gives its events and result.

## States and events

```mermaid
stateDiagram-v2
    [*] --> Opened
    Opened --> Starting: start
    Opened --> Closing: close, or no handle is left (queued messages stay owed)
    Starting --> Closing: close
    Starting --> Open: the program can take a turn (start answers)
    Starting --> Closing: any step failed, or its time ran out
    Open --> Closing: close
    Open --> Closing: no handle is left and no turn is live
    Closing --> Closed: program released and close recorded
    Closing --> Stuck: release or record failed
    Stuck --> Closing: a held handle retries
    Closed --> [*]
```

## What happens when two things meet

| First | Then | What holds |
| --- | --- | --- |
| a message is sent | the program starts | it is queued, and runs once the program is ready |
| `start()` runs | its caller stops waiting | the start goes on; with no handle left, the agent then closes |
| `start()` runs | a close | the start is cut and answers that it was closed |
| `start_after(ready)` waits | a message, or another start | the message is queued, and the start joins the one that waits |
| `start_after(ready)` waits | a close | the wait ends, no program starts, and the start answers that it was closed |
| `start_after(ready)` waits | the last handle is dropped | the wait ends, no program starts, and a queued message stays owed |
| an opened agent has a queued message | the last handle is dropped | nobody can start it, so it closes and the message stays owed |
| a start step fails | the program is already running | the program is released first; then `StartError` answers |
| a start fails | releasing the program fails too | `StartError::Left` carries the `Agent`; closing it tries again |
| a turn runs | the last handle is dropped | the turn finishes, then the agent closes |
| a review waits | the last handle is dropped | the review is declined and the turn goes on |
| a review arrives | after the last handle was dropped | the same |

Declining is needed because a review may have no deadline, and after the last
handle is gone nobody can answer it. The decline is recorded with that reason. A
permission that offers no answer for no is ended without one, with the same reason.
A review is declined once people were told of it: before that no record has it, or a
hook or a rule still decides about it.

A view from `reviews()`, `queue()` or `settings()` counts as a handle, and so does
one from `acting_as()`.

The message left owed keeps the record of its sending and no ending, as after the end
of a process, so recovery finds it. A second `agent.start()` joins the first
and gets its answer; once the agent was closed, it answers that. After a failed start it gets that failure again; a new try
is a new `Agent`. A start that failed with nothing left, and a close that released
everything, answer only when no task of the agent is left. A failed start
does not wait for that while a close waits for taken work. Once its handles are
dropped, the session can then be opened again at once. If `builder.open()` itself cannot release what it opened, the
agent it hands back can only be closed.

## Bounded rule model

[AgentStartAndDrop.tla](../../tla/services/sdk/AgentStartAndDrop.tla) follows one
opened agent, one turn sent at any point, a caller that may close or leave at any
point, and a cleanup that may fail.

| Rule | What it says |
| --- | --- |
| `OkMeansUsable` | Start answers ok only for an agent that opened up, and an open agent has a running program. |
| `FailedStartSaysWhatIsLeft` | If the program outlives a failed start, the agent still owns it. |
| `FailedStartCanBeEnded` | While the caller keeps a failed start, it can close what is left. |
| `ClosedLeavesNothing` | A closed agent has no program running and its close is recorded. |
| `WorkKeepsTheAgent` | The agent does not close while a turn is live, unless it was asked to or could not start. |
| `LeavingCutsNothing` | Dropping handles never cuts a turn. |
| `StartCanAnswer` | A start that waits is still starting or cleaning up. |
| `LeftAgentCanGo` | An opened or open agent nobody holds always has a step left that ends it. |
| `StartAnswers` | Start always answers. |
| `LeftAgentGoes` | An agent nobody holds ends closed, or stuck with its failure logged. |

The controls in `scripts/state-docs/probes/agent-start-and-drop.mjs` break each rule
that a single state can break. `StartAnswers` and `LeftAgentGoes` are promises about
whole runs; the checker cannot name one that breaks, so the "can" rules above
them carry the controls.

## What the model leaves out

A failing `open()`, a waiting close, the program dying during a turn, and more than one turn are
in [Use and close a started agent](agent-handles.md). The end of the whole
process is there too: what it leaves is recovered from the saved session.
