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
  date: 2026-12-25T05:04:35.314Z
  config: tla/services/sdk/OutsideServer.cfg
  modelDigest: 95fcb1ba3c6a85f25cbeb98a307a42bc447c35eb6e35bd71369fa2ae115dadd3
  states: 148
  held:
    - TypeOK
    - OneAgent
    - SessionIsFree
    - NoneIsForgotten
    - OnlyBrokenIsReported
    - StoreOutlivesAgents
    - StopCanFinish
    - LettingGoCanFinish
    - LettingGoFinishes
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

Opening, replacing and ending an agent hold the lock until they are done.
nessa-sdk opens a session again only once every handle of its old agent is dropped,
so ending also waits for the requests that still use the old one. The close has
answered them already. A request lets go of the agent before it takes the lock, or
the two would wait for each other.

While one agent is being closed, other sessions wait for the lock. That is right
for an example and too slow for many people.

## States and events

```mermaid
stateDiagram-v2
    [*] --> NoAgent
    NoAgent --> Kept: a message (the session is opened, then its program starts)
    Kept --> LettingGo: DELETE, and the agent closed
    Kept --> LettingGo: a request found it broken, and it closed
    LettingGo --> NoAgent: no request uses it any more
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
| requests wait for a start | the agent is ended | they are answered, and the next message waits until they let go of it, then opens the session |
| a message waits for the lock | the server is told to stop | it is answered that the server stops, and nothing is opened. One that has its agent already gets that agent's own answer |
| a message ran | it is sent again while the agent cannot start | the session's record answers it. The server asks `send` also when `start` failed, and never decides itself whether a message ran |
| a turn waits for a review | the server is told to stop | the turn is cut, its caller gets the ending, and the session still owes it |
| an agent program cannot be ended | the server is told to stop | the server names the session, shuts the records down and ends with an error |
| a message was cut | two callers send it again | one of them makes it go on, and both read the one turn |
| a restart cut a message | a later message is sent first | the later one runs, and the cut one goes on when it is sent again |
| a failure cut a message | a later message is sent first | the later one runs. The cut one is held back, and sending it again says so |
| an agent recovers from a failure by itself | a cut message is sent again | it is told that the agent is not ready, and the agent is kept |

## A message that was cut

```mermaid
stateDiagram-v2
    [*] --> Running: PUT
    Running --> Over: it ended, and that is saved
    Running --> Cut: a restart, or its agent broke
    Cut --> Running: the same PUT, which calls recovery().resume
    Cut --> HeldBack: a failure cut it and a later message ran, or it waited behind a message that hit a usage limit
    HeldBack --> Cut: the later message was itself cut before it ran
    HeldBack --> HeldBack: the same PUT answers 409
    Over --> Over: the same PUT answers with the ending
```

Opening a session runs nothing. It only writes down the endings that were known and
not saved. A person who wants a cut message to go on sends it again, so the server keeps
no list of its own: `send` finds the message, and `recovery()` says whether it is owed.
When its agent does not start, the agent is replaced like any broken one, and the
message stays cut. That a message goes on at most once at a time is the rule of
[Send one message](agent-send.md), which has the model.

## Bounded rule model

[OutsideServer.tla](../../tla/services/sdk/OutsideServer.tla) follows one session,
two agents one after the other, requests that use them and report a broken agent as late
as they like, closes that fail, and a stop at any moment.

| Rule | What it says |
| --- | --- |
| `OneAgent` | A session never has two agents. |
| `SessionIsFree` | A session is opened again only when no request uses its old agent. |
| `LettingGoCanFinish` | A request that still uses a closed agent never waits for the lock. |
| `LettingGoFinishes` | A closed agent is let go of. |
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
five seconds at most for the last answers. What a message is
told is not in it: that is nessa-sdk's answer, in
[Send one message](agent-send.md). A close is taken to answer, which is
`CloseCanFinish` of [the agent's own model](agent-handles.md).
