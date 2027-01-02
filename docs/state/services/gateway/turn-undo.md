---
id: gateway-turn-undo
title: Undo the latest turn and go back to an earlier one
kind: statechart
status: proposed
parent: gateway
summary: Undo, redo, go back and bring back are one step, a change put into the
  folder as it is now. Edits made since stay, or nothing changes.
sources:
  - design/features/gateway/turn-changes.md
diagramLinks: {}
model:
  spec: tla/services/gateway/TurnUndo.tla
  config: tla/services/gateway/TurnUndo.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2027-01-02T05:27:41.592Z
  config: tla/services/gateway/TurnUndo.cfg
  modelDigest: 8398dfa5db76cd1a392af5dc46f884cca3ab37a1af7110b63aea2dd8a333469b
  states: 962
  held:
    - TypeOK
    - EditsStay
    - OnlyWhatWasAsked
    - RefusedChangesNothing
    - NoTurnMeanwhile
    - LaterTurnsComeBackWhole
    - SetAsideEndsWithTheNextMessage
    - AnUnfinishedStepIsKnown
  broke: []
  unchecked: []
---
# Undo the latest turn and go back to an earlier one

This page is the plan for what follows [keeping what each turn changed](turn-snapshots.md).
None of it is built yet.

Everything here is the same step: *put a change into the folder*. A change goes from one
kept state of the files to another. Git combines three things: where the change starts,
the folder as it is now, and where the change ends.

| Asked | The change goes from | to |
| --- | --- | --- |
| Undo turn | what stands of the latest turn | the files before it |
| Undo one file or part | what stands of the latest turn | the same without that part |
| Redo | where the last undo ended | where it started |
| Go back to turn 3 | for each later turn, newest first: what stands of it | the files before it |
| Bring back | the folder right after going back | the folder right before |

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Planned: asked, and no turn runs
    Planned --> Idle: the same lines were changed since, the files are named
    Planned --> Written: the step is written down
    Written --> Idle: a file moved since the look, nothing changes
    Written --> Done: the files are written
    Written --> Written: Nessa stopped, the step is finished when it is back
    Done --> Idle: the step is noted, with its audit event
```

What the latest turn *stands* for is the turn's files without the parts that were undone.
Undoing and redoing change that, never the kept turn itself.

Only a kept turn can be undone. When the latest turn was not kept, nothing offers an undo.
Going back over a turn that was not kept is refused too: nobody knows what it changed.

In a shared folder the step covers only the files the turn's agent reported. An edit
somebody made in such a file while the turn ran can't be told from the agent's, and goes
with it. The state before the step is kept, so Redo brings it back.

Going back sets the later turns aside. They can come back until the next message is
sent. After that they can be opened as a chat of their own.

## Who owns what

| Fact | Owner |
| --- | --- |
| What stands of the latest turn, and the last undo | Git, in a ref of the chat beside its turns |
| A step that is under way | the same place, written before the first file is |
| Whether a turn runs or may start | the chats' service, which holds every chat that works in the folder meanwhile |
| The turns that are set aside | the chat's own history |

## Waits and failures

| Wait | What can happen meanwhile | What then |
| --- | --- | --- |
| Combining | the person edits one of the files | Git looks again right before it writes, and nothing changes |
| Writing the files | Nessa stops | the step was written down, and is finished later. A file edited since is left as it is |
| The audit event | it can't be written | the answer says it may have happened, and no other step is taken first |
| Anything | the person sends a message | it waits until the step is done |

## Rules

| Rule | Meaning |
| --- | --- |
| `EditsStay` | An edit made after the turn is never overwritten. |
| `OnlyWhatWasAsked` | A line the change does not touch stays as it is. |
| `RefusedChangesNothing` | Until the step is written down, no file has changed. |
| `NoTurnMeanwhile` | No turn of any chat runs in the folder while files are put back. |
| `LaterTurnsComeBackWhole` | Bringing the later turns back gives the files as they were. |
| `SetAsideEndsWithTheNextMessage` | Once a message is sent, nothing can be brought back over its work. |
| `AnUnfinishedStepIsKnown` | Files are never left half put back without Nessa knowing. |

## Scenario

Two lines, two turns that both change the first line, and one edit by the person. Undo
of any of the lines, redo, going back to the first turn and bringing the second back.
Nessa can stop after some of the files are written.

## Negative controls

| Control | Breaks |
| --- | --- |
| Put the files back as they were, whatever was edited since | `EditsStay` |
| Write without looking whether a file moved | `EditsStay` |
| Let a turn start during an undo | `NoTurnMeanwhile` |
| Keep the later turns after the next message | `SetAsideEndsWithTheNextMessage` |
| Write the step down only after the files | `AnUnfinishedStepIsKnown` |
