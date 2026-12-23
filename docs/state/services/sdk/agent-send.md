---
id: sdk-agent-send
title: Send one message and know what became of it
kind: statechart
status: proposed
parent: sdk
summary: Send and steer answer ok, nothing happened, or unknown. The words reach
  the agent at most once, even when the caller, a save or the agent never
  answers.
sources:
  - docs/state/tla/services/sdk/AgentSend.tla
  - design/features/agents/agent-api.md
  - crates/nessa-sdk/src/application/agent_execution/agents/scheduling.rs
  - crates/nessa-sdk/src/application/agent_execution/agents/submissions.rs
  - crates/nessa-sdk/src/application/agent_execution/sessions/manager.rs
diagramLinks: {}
model:
  spec: tla/services/sdk/AgentSend.tla
  config: tla/services/sdk/AgentSend.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-23T08:52:04.354Z
  config: tla/services/sdk/AgentSend.cfg
  modelDigest: 3c46fc357476cc4753bdf0c1b1b6109323a85d35b48a3e08a5d7608d17248851
  states: 105
  held:
    - TypeOK
    - GivenOnce
    - NoMeansNever
    - OkMeansKept
    - TakenIsSaved
  broke: []
  unchecked: []
---
# Send one message and know what became of it

`agent.send` starts a turn or queues one. `agent.steer` offers a message to the
turn that is running, and queues it when the agent declines. Both fail with
`SendError`. A message that was taken can still fail later, and then its
`TurnError` says so. `applied()` on either says what the caller may do next. See
the [agent API plan](../../../../design/features/agents/agent-api.md).

| Answer | What it means | What a caller may do |
| --- | --- | --- |
| ok | The message is saved. It will run, or it joined the running turn. | read the turn |
| `Applied::No` | The agent was not given these words and never will be. | send them again under a new id |
| `Applied::Unknown` | It may have been given them, may still be, or is owed them. | ask again with the same id |

## Who owns what

| Fact | Owner |
| --- | --- |
| Whether a message id is taken, and what it became | the saved invocation record |
| Whether the agent took a steered message | the agent's answer, recorded on that message |
| What the caller was told | derived from those two, never stored apart |

## One answer from the whole history

A message can have more than one turn: a turn that was cut is resumed by a new
one. So `applied()` never looks at the newest record alone. One pure function
reads the saved steps of the message and of every turn that resumed it, in order.

`applied()` is `No` only when all three hold:

- No turn of this message may have given the agent the words. This is the one
  thing that carries over from a turn to the one that resumes it.
- The newest turn is not owed, judged on this message's own turns. A later message
  or a usage limit can hold it back for now, and that can end, so neither makes
  the answer `No`.
- Every saved step it was decided from is in the store, the result as well as the
  ending. A step that is only in memory makes the answer `Unknown`, because the
  store still says the turn is live or unfinished, and recovery may find it.

Recovery reads the same function and then also leaves out what a later message or a
usage limit holds back. So whatever it resumes was never answered `No`.

A saved id is answered from its history before the agent asks whether it is
closed, full or not ready.

## States and events

```mermaid
stateDiagram-v2
    [*] --> Arriving
    Arriving --> Refused: input, limit or closed (No)
    Arriving --> Refused: the store refused the save (No)
    Arriving --> Owed: the save never answered but landed (Unknown)
    Arriving --> Refused: the save never answered and did not land (Unknown)
    Arriving --> Queued: send saved (Ok)
    Arriving --> Offering: steer saved
    Offering --> Joined: the agent took it (Ok)
    Offering --> Queued: the agent declined it (Ok)
    Offering --> Ended: it was never handed over (No)
    Offering --> Ended: no answer, or the process stopped (Unknown)
    Queued --> Running: it is given to the agent
    Running --> Ended: it finished
    Queued --> Owed: cut and still owed, or not all of its ending was saved (Unknown)
    Running --> Owed: cut and still owed, or not all of its ending was saved (Unknown)
    Queued --> Ended: cut for good (No, unless an earlier turn had the words)
    Running --> Ended: cut for good (Unknown)
    Owed --> Queued: recovery resumes it
    Owed --> Ended: declined (No, unless an earlier turn had the words)
```

## What happens when two things meet

| First | Then | What holds |
| --- | --- | --- |
| a send is saved | its caller stops waiting | the message still runs once |
| a save never answers | the same id is sent again | the saved record answers; a missing one is saved then |
| a steer never gets an answer | the same id is sent again | still unknown; it is never queued or offered twice |
| a message may have reached the agent | the same id comes from another sender, or as a send after a steer | the id is taken, and the answer stays unknown |
| the process stops while a steer is offered | it starts again | the message is not offered again |
| the process stops with a message queued or running | it starts again | the message is owed, and recovery resumes it |
| a message waits | a close for restart, or a failure worth retrying | it is owed, so the answer is unknown |
| a message waits | any other cut | it never ran and never will: nothing happened |
| a turn was cut and resumed | the new turn is cut before it runs | unknown: the first turn had the words |
| a turn is cut | its ending or its result cannot be saved | unknown: recovery may still find it |
| a turn is owed | the host declines it | nothing happened, if no turn ever had the words |
| an answer of nothing happened | the words go out under a new id | the agent gets them once in total |

## Bounded rule model

[AgentSend.tla](../../tla/services/sdk/AgentSend.tla) follows one message, sent
or steered, through a save that is confirmed, refused or unanswered, an agent
that takes, declines or ignores it, a caller that leaves, cuts whose ending may be
lost, restarts, and recovery that resumes or declines.

Recovery is the one exception to "once". It resumes a turn that was cut while it
ran, so the agent can see the same words again, behind a notice that says so. That
is what the code does today, on purpose. The docs of `send` and `recovery` say it.

| Rule | What it says |
| --- | --- |
| `GivenOnce` | The agent is given the words at most once, counting a resend after "nothing happened" and not counting recovery. |
| `NoMeansNever` | "Nothing happened" means the agent was not given the words and will not be. |
| `OkMeansKept` | Ok is answered only for a saved message. |
| `TakenIsSaved` | The agent is given only words that were saved first. |

The controls in `scripts/state-docs/probes/agent-send.mjs` break each rule.

## What the model leaves out

It assumes that a save that never answered has either landed or not by the time
the same id is sent again. The session makes this true today by settling
its pending writes before it reads the record. A caller that uses a new id after
`Unknown` can give the words twice; the SDK cannot prevent that. How a steered
message meets a stop is in [mid-turn input](mid-turn-input.md). A steer aimed
at a running turn that fell back to the queue and was cut before it ran is never resumed today, so it is
not owed and nothing happened. The model also lets it be owed, which is one more
case than the code has.
