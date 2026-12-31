---
id: gateway-chat-work
title: Add a chat's work to its project
kind: statechart
status: implemented
parent: gateway
summary: A chat's work goes from its own copy onto the branch it started from,
  and can be taken back, without touching open edits or anyone else's commits.
sources:
  - design/features/gateway/chat-work.md
  - crates/nessa-away/src/application/own_copies/work.rs
  - crates/nessa-away/src/infrastructure/worktrees/work.rs
  - crates/nessa-away/src/infrastructure/working_copies.rs
  - crates/nessa-conversation/src/application/service/creating/chat_work.rs
  - crates/nessa-gateway-chat-work/src/handlers.rs
sourceRevision: "8e124230c8e36d64a67cb3e72dd016f76aedf952"
diagramLinks: {}
model:
  spec: tla/services/gateway/ChatWork.tla
  config: tla/services/gateway/ChatWork.cfg
modelCheck:
  sourceRevision: "2964f20baa52ca93b784bd51cd875c223bac0681"
  checker: tlc-1.7.4
  date: 2026-12-30T09:56:02.361Z
  config: tla/services/gateway/ChatWork.cfg
  modelDigest: e5f4aae23da033d98498d1d1959c5455cb13c41caa90a65f27dfabc944cd5085
  states: 1039
  held:
    - TypeOK
    - EditsStay
    - CommitsStay
    - AddBringsAll
    - UndoTakesOnlyTheAdd
    - KnowsWhatLanded
    - NoTurnMeanwhile
    - OneAtMostIsUnnoted
  broke: []
  unchecked: []
---
# Add a chat's work to its project

A chat with [its own copy](own-copies.md) works on a branch of its own. Adding brings
that work onto the branch the chat started from, called the target here. Undo takes
the last add back.

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Idle: a step that landed has no audit event yet, it is written first
    Idle --> Saved: add, open changes become a commit on the chat's branch
    Saved --> Planned: the combined result is made, nobody sees it yet
    Saved --> Idle: nothing is new, or Git can't combine it
    Idle --> Planned: undo, the result without the last add is made
    Planned --> Written: the step is written down
    Written --> Idle: the target moves to the result, and the audit event is written
    Written --> Idle: an open edit is in the way, the step is struck out
    Written --> Saved: somebody else moved the target, at most three tries
```

The chat does not add while a turn runs in it, in a thread that shares its copy, or in
the folder of the chat that started it, where the work of a thread goes. No turn starts in
any of them until it is done. None of them is deleted or moved to
another machine meanwhile either: Nessa reads who asks, whether the chat still stands and
where it works again once it holds them all. One chat adds at a time in a repository.

Saving is a step of its own on the chat's branch: it is written down, the branch moves
from the commit the save was made for, and the audit event is written.

When Git can't combine it, [the chat's agent does](chat-work-combine.md).

Git makes the combined result without a folder, so nothing a person sees changes until
the target moves. The target moves in one step, and only from the commit the result was
made for.

## Who knows what

Git alone knows whether a step landed: it did when the target's history has the step's
commit. Nessa writes down each step's commit before the target moves, and never writes
that it landed. So after a stop halfway there is nothing to repair but the audit log.

Nessa knows which steps have their audit event. One that landed without it gets it
before the next step, or the next time Nessa looks at its copies. When Nessa saw the step
land, that is written down too, so the event does not depend on what happens to the
branch later. A copy that owes an event, or has a step Git could not be asked about, is
not cleaned up.

## Adding again after an undo

An undo leaves the chat's commits in the target's history. A plain merge would then find
nothing to add. So an add that follows an undo first turns the undo around, and combines
the chat's newer work with that.

## Rules

| Rule | Meaning |
| --- | --- |
| `EditsStay` | An edit a person has open in the project's folder is never overwritten. |
| `CommitsStay` | A commit somebody else made on the target is never dropped. |
| `AddBringsAll` | After an add, all of the chat's saved work is on the target, also after an undo. |
| `UndoTakesOnlyTheAdd` | An undo takes away what the last add brought, and nothing else. |
| `KnowsWhatLanded` | Every step that landed was written down before. |
| `NoTurnMeanwhile` | The agent writes nothing in the copy while its work is added. |
| `OneAtMostIsUnnoted` | At most the last step that landed is without its audit event. |

## Scenario

One chat with two pieces of work, one target and three steps. Somebody else, or another
chat, commits to the target at any moment. A person can have an edit open in a file the
work also changes. Nessa can stop after it wrote a step down, or fail to write a step's audit event. The model leaves out
conflicts between two changes of the same lines: Git finds those before anything is
written down. It takes the save as one instant, though it is written down and moves its
branch as an add does, and nobody resets the target. The tests cover all three.

## Negative controls

| Control | Breaks |
| --- | --- |
| Move the branch without looking whether somebody else did | `CommitsStay` |
| Write over an open edit | `EditsStay` |
| Add again after an undo with a plain merge | `AddBringsAll` |
| Undo by going back to what was there before | `CommitsStay` or `UndoTakesOnlyTheAdd` |
| Write a step down only after it landed | `KnowsWhatLanded` |
| Let a turn start during an add | `NoTurnMeanwhile` |
| Go on while an earlier step has no audit event | `OneAtMostIsUnnoted` |
