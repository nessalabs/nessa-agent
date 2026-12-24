---
id: sdk-turn-goes-on
title: One message through every run of its turn
kind: statechart
status: implemented
parent: sdk
summary: A turn that was cut goes on in a new run. Its message keeps one id, and
  that id stops it, reads it and says how it ended, whichever run is the newest.
sources:
  - docs/state/tla/services/sdk/TurnGoesOn.tla
  - design/features/agents/agent-api.md
  - crates/nessa-agent-engine/src/agent_execution/agents/resumption.rs
  - crates/nessa-agent-engine/src/agent_execution/agents/recovery.rs
  - crates/nessa-agent-engine/src/agent_execution/agents/stopping.rs
  - crates/nessa-agent-engine/src/handles/recovery.rs
  - crates/nessa-agent-engine/src/handles/turn.rs
diagramLinks: {}
model:
  spec: tla/services/sdk/TurnGoesOn.tla
  config: tla/services/sdk/TurnGoesOn.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-24T21:52:42.070Z
  config: tla/services/sdk/TurnGoesOn.cfg
  modelDigest: a132b05be32ca7b5e1bcbf3ca0a87152c47f26f8d7e384d25f33171a192d089d
  states: 1501
  held:
    - TypeOK
    - OkMeansNeverAgain
    - EndedMeansOver
    - NoMeansUntouched
    - LateIsTold
    - OverIsFinal
    - OwedIsTrue
    - StopCanAnswer
  broke: []
  unchecked: []
---
# One message through every run of its turn

A restart, or a failure that passes, cuts a turn. Recovery then goes on with it in a
new run, up to three times. The engine gives each run an id of its own. A caller never
needs those: every id that a handle gives out is the id the message was sent under, and
`agent.turn(id)` gives a `Turn` for it. An id of a run, as saved records hold them, finds
its message too. See the
[agent API plan](../../../../design/features/agents/agent-api.md).

## Who owns what

| Fact | Owner |
| --- | --- |
| Which run of a message is the newest | the saved session. The next run's id follows from the one before it |
| Where the message is by its own saved steps: owed, or over | `nessa-agent-core`, for every order in which saves can have landed ([sending](agent-send.md)) |
| Whether this process holds the run, so that it waits, runs or settles | the agent |
| Whether a later message or a usage limit holds an owed one back | `nessa-agent-core`, over the session. It decides what `recovery().list()` names and what may be resumed, and nothing else |
| Whether a run was stopped, and by whom | that run's record ([stopping](turn-stop.md)) |
| Which run a `Turn` gives events and a result of | the `Turn`, fixed when it is made |

**One look.** The first three together say where a message is, and one function answers
it. `turn`, `stop`, `resume`, `decline` and `state()` all read that answer and none works out its own.
What a call then does, it does in the same step, before anything else can move the message,
on a task of the agent. So a caller that stops waiting leaves nothing half done.

## States and events

```mermaid
stateDiagram-v2
    [*] --> Waits
    Waits --> Runs: the agent gets it
    Waits --> Settles: cut, or a stop takes it out
    Runs --> Settles: it finishes, fails, is cut, or a stop ends it
    Settles --> Over: its ending is saved, and nothing is owed
    Settles --> Owed: its ending is saved, and it can go on
    Waits --> Owed: the process dies
    Runs --> Owed: the process dies, and no stop was saved
    Runs --> Over: the process dies, and a stop was saved
    Settles --> Owed: the process dies or the save fails, and what was saved can go on
    Settles --> Over: the process dies or the save fails, and what was saved ends it
    Owed --> Waits: recovery resumes it, as the next run
    Owed --> Over: declined, out of resumes, or left behind for good by a later message
    Over --> [*]
```

Only a process that holds a run can settle it. When it dies, the message is judged by what
was saved. With a result and no ending, the result and a saved stop decide: a cut run and a
failure that passes are owed, and anything else is owed only its ending, which `settle`
writes.

## What each call answers

| Call | Waits or runs | Settles | Owed | Over |
| --- | --- | --- | --- | --- |
| `turn.stop()` | stops the newest run, saves that, and says ok | waits until it is owed or over. `Closed` when this agent is closing | declines the message, also one that a later message holds back. `Closed` when this agent is closed | `Ended` |
| a new `Turn` | events of the newest run, `Skipped` first when it began earlier or is not the first run | the events left, and its result once the ending is saved | ends at once, and its result is an error that says `owed()` | ends at once, with the result |
| `recovery().resume(id)` | `NotOwed` | `NotOwed` | the `Turn` of the next run, or `HeldBack` | `NotOwed` |
| `recovery().decline(id)` | `NotOwed` | `NotOwed` | declines the message | `NotOwed`, and ok when it was declined |

**Ok is saved first.** A stop answers ok only when the stop is in the store, so it also
holds when the process dies right after. The agent program is told before that save, so
nothing runs on while the store is slow. When the save fails the stop says `Unrecorded`:
the run ends, but after a crash the message may be owed.

**Two people stop at once.** The record names the first. The second is told ok while the
run goes on ending or its stop declines the message too, and `Ended` when the first has
already ended it. An agent program that has just ended the turn can refuse the second stop;
that says `Undelivered`, and asking again says `Ended`.

A result is `Ok` only when the message is over for good. A run that a close for a restart
cut ends as `TurnError::Closed`, with `owed()` true.

A `Turn` never changes its answer. One that ended because its run was cut stays ended,
and its result still says that the message was owed then. Ask for a new one to follow
the next run. Its `stop()` acts on the message, so it reaches the next run too. Once the
agent of a `Turn` is gone its `stop()` says `Closed`, because the message may still be owed.

`recovery().decline(id)` is for a host that will not go on with a message. It never stops a
run, and it works on an agent that never started or is closed. A person's stop is
`turn.stop()`.

## Names

A message keeps one id. Two things still need the run:

- **A review.** The agent program numbers its reviews from the start each time it is
  opened, so after a restart another review can have the same number. `ReviewId` therefore
  names the run as well, inside its text. A late answer to a review of the old run finds
  nothing, and never approves the new one.
- **A record that a host saved under a run's id.** The function that finds a message by
  the id of one of its runs is there for it.

`send` refuses an id that looks like one the engine gives to a next run.

## What happens when two things meet

| First | Then | What holds |
| --- | --- | --- |
| recovery resumes the message | a stop | the stop stops the new run |
| a stop declines the message | recovery | `NotOwed`: nothing is resumed |
| recovery resumes the message | another resume of it | the second says `NotOwed`. There is one next run and one record of it |
| a resume or a stop is under way | its caller goes away | it is finished all the same |
| a stop was saved | a close for a restart, or the process dies | the message is not owed, so nothing resumes it |
| a run failed and its ending is being saved | a stop | the stop waits for that save. It then declines the message, or says that it has ended |
| the save of an ending fails | a stop that waits for it | the agent has stopped, so it says `Closed` |
| a message is owed, and a later one waits | a stop of the first | it is declined and saved, so it stays away when the later one is cut |
| the agent is closed | a stop of an owed message | `Closed`: whoever opens the session next decides, and nothing was changed |

## Bounded rule model

[TurnGoesOn.tla](../../tla/services/sdk/TurnGoesOn.tla) follows one message through
two runs, closes and later agents. The process can die at any step, any save of a stop or
an ending can fail, and a later message can hold the message back. Two calls stop it, or
one `Turn` reads it.

| Rule | What it says |
| --- | --- |
| `OkMeansNeverAgain` | After a stop said ok, no other run begins and the message is not owed, also when the process dies. |
| `EndedMeansOver` | "Ended" is answered only for a message that is over for good. |
| `NoMeansUntouched` | A stop that says "Ended", "Closed" or "Unsupported" did not end the run. |
| `LateIsTold` | A `Turn` that joined late says so before it gives an event. |
| `OverIsFinal` | A result that says "over" stays true. |
| `OwedIsTrue` | A result says "owed" only for a run that was owed. |
| `StopCanAnswer` | A stop never waits for a run that no process holds. |

The controls in `scripts/state-docs/probes/turn-goes-on.mjs` break each rule.

## What the model leaves out

These are held by engine tests, named in the rules of the plan:

- one look and one step are really one, for a stop, a resume and a decline that meet, and
  when their caller goes away;
- a review answered after a restart with the id of the old one;
- which saved steps make a message owed. The proofs and the comparison of
  `nessa-agent-core` cover every order of saves, also a result without an ending.

A save that never answers keeps its caller waiting, as everywhere in the engine. A stop
and a new `Turn` are followed in separate walks: to each, the other is one more way for the
run to end. How a stop reaches one run is in [Stop one turn](turn-stop.md); here it holds
at once. The engine allows three resumes, so four runs. The model has two, because
each next run begins the same way; it was also run once with three.

A steer that joined a running turn has no run of its own: its id finds the turn it joined,
and so does its stop. When that turn is resumed, the steer's words are not sent again. A
steer whose answer never came stays `Unresolved`, as [sending](agent-send.md) says: a stop
of it says `Ended`, because nothing will ever send it.
