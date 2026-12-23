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
  date: 2026-12-23T08:25:46.470Z
  config: tla/services/sdk/AgentSend.cfg
  modelDigest: a03ac1ce5eff9a5b0be43cac9ba1fefd9e59aee53449f5a7412e1bf21be02378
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
reads the saved steps of the message and of every turn that resumed it, in
order, and keeps a small fixed state:

| What it keeps | Set by |
| --- | --- |
| the words may have been given | a turn that ran, or a steer that was offered and not refused |
| the work is still owed | a cut or failure that leaves it owed; cleared by a resume, an ending or a decline |
| the ending is saved | the saved step itself |

`applied()` is `No` only when the words were never given, nothing is owed and the
ending is saved. An ending that is only in memory is always `Unknown`: the saved
record still says the turn is live, and recovery will find it. Recovery reads the
same function, so it cannot disagree with what the caller was told.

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
    Queued --> Owed: cut and still owed, or the ending was not saved (Unknown)
    Running --> Owed: cut and still owed, or the ending was not saved (Unknown)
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
| a turn is cut | its ending cannot be saved | unknown: recovery still finds it |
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
message meets a stop is in [mid-turn input](mid-turn-input.md). A steer that
fell back to the queue and was then cut is never resumed today; the model lets it
be, and the answer is `Unknown` either way.
