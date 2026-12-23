---
id: gateway-follow-start
title: Send a fresh start in parts
kind: statechart
status: proposed
parent: gateway
summary: A list too large for one frame is sent in parts. A cut goes on from the
  last part taken, and a later start replaces the caller's rows only when all of
  it is here.
sources:
  - design/features/gateway/following.md
  - crates/nessa-gateway/src/product/subscription/list_feed.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/FollowStart.tla
  config: tla/services/gateway/FollowStart.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-23T08:32:03.819Z
  config: tla/services/gateway/FollowStart.cfg
  modelDigest: def712833c4076b5ee71d6cae7dbbbf8e478dc2cc06c555b7b9d317dbaf892b0
  states: 1507
  held:
    - ShowsHalfOnlyAtFirst
    - AStartIsOneMoment
    - NothingMadeUp
    - NeverStuck
    - Arrives
  broke: []
  unchecked: []
---
# Send a fresh start in parts

A fresh start can be larger than one frame, such as a long list of chats. This page
follows how one is sent in parts while the list keeps changing. It is a design.

```mermaid
stateDiagram-v2
    [*] --> Walking: the place does not count / first part, whole
    Walking --> Walking: next row, newest first
    Walking --> CatchingUp: every row told
    CatchingUp --> CatchingUp: one change made meanwhile
    Walking --> Following: nothing more to say / the caller shows it
    CatchingUp --> Following: nothing more to say / the caller shows it
    Following --> Following: one later change
    Walking --> Walking: cut / go on after the last part taken
    CatchingUp --> CatchingUp: cut / go on after the last part taken
    Following --> Walking: the place does not count
```

A start notes the newest change when it begins. It walks the rows that were not
changed since, newest first, and then tells what changed meanwhile, oldest first. A
row that changed or went away behind the walk is told there, in its newest state.

## When a start is complete

`more` says that the source had more to tell when it read this part. A start is
complete at the first part without it. At that moment the parts add up to what was
stored, all at once. Ending a start when the walk ends would leave out a row that
changed during the walk.

The client's loop puts the parts together. A caller that already shows something gets
the start in one piece, when it is complete. A caller that shows nothing yet gets the
parts as they come, so a list appears from its first frame, and the follow's state
stays `opening` until the start is complete.

The place that comes with a part says how far the walk got. The source makes it and
nobody else reads it, so a cut in the middle goes on where it was. A source may give no
place until the last part, when its rows are few or it cannot say where it stands. Then a
cut begins the start again. The rules hold for that too, run by hand.

However long, a start counts once towards the room for waiting changes. The caller holds
all of it in the end, so it cannot fill the memory more than showing it does. Without
this, a slow caller of a source without such places would begin the same start for ever.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `AStartIsOneMoment` | A complete start is exactly what was stored when its last part was read. |
| `ShowsHalfOnlyAtFirst` | Once a caller has shown a whole start, a later one shows nothing until it is complete. |
| `NothingMadeUp` | No row is shown at a change it never had. |
| `NeverStuck` | With nothing left to send or take, the caller shows exactly what is stored. |
| `Arrives` | Once changes and faults stop, the caller shows exactly what is stored. |

Checked with two rows, four changes and one fault: a cut, changes forgotten, or both
at once. Two faults hold too, run by hand. If changes come faster than they can be
sent, a start does not complete until they slow down.

The controls are in
[follow.mjs](../../../../scripts/state-docs/probes/follow.mjs).
