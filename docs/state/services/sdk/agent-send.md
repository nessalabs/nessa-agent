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
  date: 2026-12-23T08:18:56.632Z
  config: tla/services/sdk/AgentSend.cfg
  modelDigest: 1f1bdcb33725cbd504a35abfc90c810ded1659f52a2bc066ee778346ab6c86cb
  states: 75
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

`applied()` follows the record, not the name of the error. It is `No` only when
the id has no record, or its record is final: the agent was never offered the
words and nobody owes them. A saved id is answered from its record before the
agent asks whether it is closed, full or not ready.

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
    Offering --> Ended: the agent never answered (Unknown)
    Offering --> Ended: the process stopped
    Queued --> Ended: it ran
    Queued --> Owed: the process stopped, or a close for restart (Unknown)
    Queued --> Owed: the turn ahead or the start failed and may be tried again (Unknown)
    Queued --> Ended: any other cut before it ran (No)
    Owed --> Queued: recovery
```

## What happens when two things meet

| First | Then | What holds |
| --- | --- | --- |
| a send is saved | its caller stops waiting | the message still runs once |
| a save never answers | the same id is sent again | the saved record answers; a missing one is saved then |
| a steer never gets an answer | the same id is sent again | still unknown; it is never queued or offered twice |
| a message may have reached the agent | the same id comes from another sender, or as a send after a steer | the id is taken, and the answer stays unknown |
| the process stops while a steer is offered | it starts again | the message is not offered again |
| the process stops with a message queued | it starts again | the message is owed and runs once |
| a message waits | a close for restart | it is owed, so the answer is unknown; recovery runs it once |
| a message waits | the turn ahead of it, or the start, fails | owed if that failure may be tried again, else it never ran |
| a message waits | any other cutting close | it never ran and never will: nothing happened |
| an answer of nothing happened | the words go out under a new id | the agent gets them once in total |

## Bounded rule model

[AgentSend.tla](../../tla/services/sdk/AgentSend.tla) follows one message, sent
or steered, through a save that is confirmed, refused or unanswered, an agent
that takes, declines or ignores it, a caller that leaves, closes, and restarts.

| Rule | What it says |
| --- | --- |
| `GivenOnce` | The agent is given the words at most once, counting a resend after "nothing happened". |
| `NoMeansNever` | "Nothing happened" means the agent was not given the words and will not be. |
| `OkMeansKept` | Ok is answered only for a saved message. |
| `TakenIsSaved` | The agent is given only words that were saved first. |

The controls in `scripts/state-docs/probes/agent-send.mjs` break each rule.

## What the model leaves out

It assumes that a save that never answered has either landed or not by the time
the same id is sent again. The session makes this true today by settling
its pending writes before it reads the record. A caller that uses a new id after
`Unknown` can give the words twice; the SDK cannot prevent that. How a steered
message meets a stop is in [mid-turn input](mid-turn-input.md).
