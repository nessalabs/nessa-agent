---
id: sdk-outside-server
title: A server that keeps agents, outside our workspace
kind: statechart
status: implemented
parent: sdk
summary: The outside example's server keeps at most one agent for each session,
  opens it with the first message, replaces it when it broke, and closes all of
  them before it lets go of the records.
sources:
  - docs/state/tla/services/sdk/OutsideServer.tla
  - design/features/agents/outside-server.md
  - crates/nessa-sdk/examples/outside-server/src/main.rs
  - crates/nessa-sdk/examples/outside-server/src/sessions.rs
diagramLinks: {}
model:
  spec: tla/services/sdk/OutsideServer.tla
  config: tla/services/sdk/OutsideServer.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-23T20:52:13.097Z
  config: tla/services/sdk/OutsideServer.cfg
  modelDigest: cb29c2f0f0f1e60e0396523c9fa573216cd846a807889602f655f7503d5d4d21
  states: 165
  held:
    - TypeOK
    - OneAgent
    - NoneIsForgotten
    - OnlyBrokenIsReported
    - StoreOutlivesAgents
    - StopCanFinish
    - StopFinishes
  broke: []
  unchecked: []
---
# A server that keeps agents, outside our workspace

One chart follows one session of the
[example server](../../../../design/features/agents/outside-server.md). What an
agent does while it runs is in [Use and close a started agent](agent-handles.md),
and what a dropped or failed start leaves is in
[Start an agent and let its handles go](agent-start-and-drop.md). The server adds
no second opinion about either: it only decides which agent a session has.

## Who owns what

| Fact | Owner |
| --- | --- |
| Which agent a session has, and whether the server still opens any | one map in `Sessions`, behind one lock |
| Whether an agent can take a message | the agent: `start` and `send` say so |
| Which reviews wait | the agent: `reviews().list()` |
| What was said, and which messages are known | the session's records |

Opening, replacing and ending an agent hold the lock until they are done, so
nobody sees a session between two agents. While one agent is being closed, other
sessions wait for the lock. That is right for an example and too slow for many
people.

## States and events

```mermaid
stateDiagram-v2
    [*] --> NoAgent
    NoAgent --> Kept: a message (the session is opened, then its program starts)
    Kept --> NoAgent: DELETE, and the agent closed
    Kept --> NoAgent: a request found it broken, and it closed
    Kept --> Kept: it could not be closed (the next request tries again)
    NoAgent --> Stopping: the server is told to stop
    Kept --> Stopping: the server is told to stop
    Stopping --> [*]: agents closed, then records shut down
```

## What happens when two things meet

| First | Then | What holds |
| --- | --- | --- |
| a message opens a session | another message for it | both use the one agent, and wait for one start |
| a message opens a session | its caller hangs up | the opening goes on in a task of its own, so the next message finds the agent |
| two requests find an agent broken | the first replaces it | the second one's report names the old agent, so the new one is left alone |
| a message | the server is told to stop | it is answered that the server stops, and nothing is opened |
| a turn waits for a review | the server is told to stop | the turn is cut, its caller gets the ending, and the session still owes it |
| an agent will not close | the server is told to stop | the server names the session, shuts the records down and ends with an error |

A session that still owes a turn does not run it by itself after the restart: the
agent API has no call for that yet (`recovery()` in the
[agent API plan](../../../../design/features/agents/agent-api.md)).

## Bounded rule model

[OutsideServer.tla](../../tla/services/sdk/OutsideServer.tla) follows one session,
up to three agents one after the other, requests that report a broken agent as late
as they like, closes that fail, and a stop at any moment.

| Rule | What it says |
| --- | --- |
| `OneAgent` | A session never has two agents. |
| `NoneIsForgotten` | An agent that may still run is kept, or the server said so as it stopped. |
| `OnlyBrokenIsReported` | A late report never closes the agent that took over. |
| `StoreOutlivesAgents` | The records are shut down after the last agent, or after the server said which one may still run. |
| `StopCanFinish` | A server that stops always has a step left. |
| `StopFinishes` | Told to stop, the server stops. |

The controls in `scripts/state-docs/probes/outside-server.mjs` break each rule a
single state can break.

## What the model leaves out

More than one session: the map holds them apart, and they share only the lock. A
caller that does not read its answer cannot hold the server up, because it waits
five seconds at most for the last answers. A close is taken to answer, which is
`CloseCanFinish` of [the agent's own model](agent-handles.md).
