---
id: gateway-turn-snapshots
title: Keep what each turn changed
kind: statechart
status: implemented
parent: gateway
summary: A chat's files are kept right before a turn starts and right after it
  ends. A turn that could not be kept says so, and never holds up the agent.
sources:
  - design/features/gateway/turn-changes.md
  - crates/nessa-changes/src/application/turns.rs
  - crates/nessa-changes-git/src/turns.rs
  - crates/nessa-changes-git/src/look.rs
  - crates/nessa-changes-git/src/room.rs
  - crates/nessa-conversation/src/application/service/sending/kept_turns.rs
  - crates/nessa-agent-engine/src/agent_execution/hooks/invocation.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/TurnSnapshots.tla
  config: tla/services/gateway/TurnSnapshots.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2027-01-02T06:54:15.468Z
  config: tla/services/gateway/TurnSnapshots.cfg
  modelDigest: 4a9ae9556cfa763c759854d3421cdf3f7b4e7759b85c1d265c30e6a013b9dea2
  states: 1292
  held:
    - TypeOK
    - StartHasNothingOfTheTurn
    - EndHasAllOfTheTurn
    - EndHasNothingLater
    - MissingIsNotEmpty
    - OneTurnAtATime
  broke: []
  unchecked: []
---
# Keep what each turn changed

One chart follows one turn. A turn is the message a person or an app sent, with
everything steered into it and every time it was resumed.

```mermaid
stateDiagram-v2
    [*] --> Starting: the message is about to go to the agent
    Starting --> Running: the files before it are kept
    Starting --> RunningUnkept: two seconds passed, or the files can't be read
    Running --> Ending: the turn ends
    Ending --> Kept: the files after it are kept
    Ending --> NotKept: they can't be read
    RunningUnkept --> NotKept: the turn ends
    Running --> Running: Nessa stopped and the turn is resumed
    Kept --> Running: a turn that was cut off is resumed
    Running --> NotKept: Nessa stopped and nobody resumed it
    Kept --> [*]
    NotKept --> [*]
```

The agent gets the message only after the files are kept, or after two seconds. A look
at the files that is not done by then goes on, because it makes the next one quick, but
what it saw is dropped: the agent may have written by then.

One look at a time runs in a folder. So the next turn's "before" always comes after the
last turn's "after".

## Who owns what

| Fact | Owner |
| --- | --- |
| The files before and after a turn | Git, in `refs/nessa/turns/<chat>/<turn>`: a mark that says it is not kept, then a start commit in its place, then an end commit whose parent is the start |
| Whether a turn was kept | the same ref. A mark, or a start without an end once no turn runs, was not kept |
| Whether a turn runs, and when it ends | the agent engine, through its invocation hook |
| Which folder a chat works in | `ConversationService` |
| Which look runs in a folder | `TurnChanges`, one lock for each folder |
| Which files the agent said it changed | the chat's own history, every attempt of the turn |
| Which files were there but not kept, because Git ignores them or they are too large | a list beside the start commit |

Nothing else keeps a copy of these. The window asks each time. Whose change it was in a
copy two chats share is [a chart of its own](turn-sharing.md).

A file that was there before the turn and only could not be kept is never told as new.
The turn says instead that not everything was kept. So a later undo never deletes it.

Git removes objects that nothing holds after two weeks. The index that makes a look quick
names such objects, so it is made anew each week, and whenever Git can't use it.

## Waits and failures

| Wait | What can happen meanwhile | What then |
| --- | --- | --- |
| Before the turn, at most two seconds | the folder is large or slow | the turn starts and is not kept |
| | the person presses Stop | the turn stops, the look is dropped |
| | Git is missing, or the folder is not in a repository | the turn starts, and nothing is said about it |
| After the turn | the window asks for the list | after five seconds the list says that a turn is still being kept, and the window asks again |
| | the next message is sent | its "before" waits for this "after", within its two seconds |
| | the person edits a file | in the instant before the look, the edit counts as the turn's |
| | Nessa stops | the turn has a start and no end, so it was not kept |
| Writing the ref | another look at the same turn wrote it | the ref moves only from what it was read as |

## Rules

| Rule | Meaning |
| --- | --- |
| `StartHasNothingOfTheTurn` | What is kept as "before" has nothing the agent wrote in that turn. |
| `EndHasAllOfTheTurn` | What is kept as "after" has all of it. |
| `EndHasNothingLater` | It has nothing of a later turn. |
| `MissingIsNotEmpty` | A turn is shown as changing nothing only when it changed nothing. |
| `OneTurnAtATime` | Nothing is kept for a turn that has not started. |

## Scenario

Two turns, one piece of work in each, and a person who writes at any moment. A look at
the files can fail or come too late, and Nessa can stop once, with or without the turn
being resumed. The model takes reading the files as one instant. Really it takes some
milliseconds, and a person's edit in that time can count for either side.

## Negative controls

| Control | Breaks |
| --- | --- |
| Keep a start that came after the agent began | `StartHasNothingOfTheTurn` |
| Keep the earlier end of a turn that is resumed | `EndHasAllOfTheTurn` |
| Look at the end before the turn has ended | `EndHasAllOfTheTurn` |
| Let the next turn start before the last one's end is kept | `EndHasNothingLater` |
| Show a turn that was not kept as one that changed nothing | `MissingIsNotEmpty` |
