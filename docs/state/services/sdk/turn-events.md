---
id: sdk-turn-events
title: Read what a turn does
kind: statechart
status: implemented
parent: sdk
summary: A turn handle gives its turn's events in order from the first, says so
  when a slow reader missed some, and always gives the result.
sources:
  - docs/state/tla/services/sdk/TurnEvents.tla
  - design/features/agents/agent-api.md
  - crates/nessa-agent-engine/src/agent_execution/agents/live_events.rs
  - crates/nessa-agent-engine/src/handles/turn.rs
diagramLinks: {}
model:
  spec: tla/services/sdk/TurnEvents.tla
  config: tla/services/sdk/TurnEvents.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-23T08:43:33.383Z
  config: tla/services/sdk/TurnEvents.cfg
  modelDigest: eb77c64801e05274f43ff3047f4e3b58be9414d77826a18a288236763c6c1882
  states: 279
  held:
    - TypeOK
    - GapIsTold
    - GivenInOrder
    - EndsOnlySettled
    - LastIsGiven
    - ResultNeedsSettlement
    - ReaderCanFinish
    - ResultCanBeRead
    - ReaderEnds
    - ResultArrives
  broke: []
  unchecked: []
---
# Read what a turn does

`agent.send` returns a `Turn`. `turn.next()` gives its events and `None` at the
end; `turn.result()` gives how it ended. A reader never slows the agent down,
and dropping a `Turn` never stops the turn. See the
[agent API plan](../../../../design/features/agents/agent-api.md).

The older `subscribe` gives one shared stream for all turns, and an error in place of
the events a slow reader missed. It goes when our own callers use a `Turn`.

## Who owns what

| Fact | Owner |
| --- | --- |
| The events of a turn, in order | the engine, saved in the session |
| Whether and how the turn ended | the turn's settlement |
| How far this reader has got | this `Turn` handle |

## States and events

```mermaid
stateDiagram-v2
    [*] --> Reading: the handle opens before the message is admitted
    Reading --> Reading: next event
    Reading --> Skipped: more unread events than the handle holds
    Reading --> Skipped: joined a turn already running
    Reading --> Skipped: an event could not be saved
    Skipped --> Reading: the caller is told, then the oldest kept event
    Reading --> Ended: the turn settled and every kept event was given
    Ended --> [*]
```

A skipped event may have been a review. After a gap the reader asks
`agent.reviews().list()`, which reads the waiting reviews and not the events.

The result does not go through this buffer. It is read from the settlement, so
a reader that skipped events still gets it.

## What happens when two things meet

| First | Then | What holds |
| --- | --- | --- |
| the turn is admitted | its first event comes at once | the handle was already open, so it is not missed |
| the reader is slow | the buffer fills | the oldest unread events go; the next call says so |
| the turn settles | events are still unread | they are given before the end |
| the same id is sent again | the turn is running, or went on under another id | the new handle says that earlier events were skipped |
| an event arrives | it cannot be saved | it is not given; the handle says so in its place, and the turn fails |

## Bounded rule model

[TurnEvents.tla](../../tla/services/sdk/TurnEvents.tla) follows four events, a
handle that holds two, and a second handle that joins at any point.

| Rule | What it says |
| --- | --- |
| `GapIsTold` | A reader is told about every gap, not only the first. |
| `GivenInOrder` | Events are given oldest first, each at most once. |
| `EndsOnlySettled` | The events end only after the turn did. |
| `LastIsGiven` | A handle that was there from the start is given the last event. |
| `ResultNeedsSettlement` | There is no result before the turn settled. |
| `ReaderCanFinish` | After the turn settled, a reader always has a step left that ends it. |
| `ResultCanBeRead` | After the turn settled, nothing the reader did hides the result. |
| `ReaderEnds` | A reader that keeps asking reaches the end. |
| `ResultArrives` | The result can always be read. |

The controls in `scripts/state-docs/probes/turn-events.mjs` break each rule
that a single state can break. `ReaderEnds` and `ResultArrives` are promises about
whole runs; the checker cannot name one that breaks, so the "can" rules above
them carry the controls.

## What the model leaves out

The real buffer keeps 256 events or 32 MiB for each handle, and always the newest
one. A turn that a restart resumes goes on under a new id, and its events do not
reach a `Turn` of the old one yet: that one says that it skipped them. Reading the
missed events back from the session, and events that belong to no turn, are not
part of a `Turn`.
