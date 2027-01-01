---
id: gateway-old-worktrees
title: Clearing up worktrees that no chat has
kind: statechart
status: implemented
parent: gateway
summary: A kept worktree in which nothing changed for a week is removed by
  itself, after what is in it was saved.
sources:
  - crates/nessa-away/src/application/own_copies.rs
  - crates/nessa-away/src/application/own_copies/clear_up.rs
  - crates/nessa-away/src/application/own_copies/removed.rs
  - crates/nessa-away/src/application/gateway_choice.rs
  - design/features/gateway/worktree-clear-up.md
sourceRevision: "284e09f26cd985f026cce6456cefc2c73b9413cd"
diagramLinks: {}
model:
  spec: tla/services/gateway/OldWorktrees.tla
  config: tla/services/gateway/OldWorktrees.cfg
modelCheck:
  sourceRevision: "284e09f26cd985f026cce6456cefc2c73b9413cd"
  checker: tlc-1.7.4
  date: 2026-12-31T23:56:43.918Z
  config: tla/services/gateway/OldWorktrees.cfg
  modelDigest: 7266151083f7120fd7a6bee87101c5de14b8c58f7325ac4d362a21fe3787c849
  states: 1668
  held:
    - TypeOK
    - NothingLost
    - OnlyWhenOn
    - OnlyWhatIsOld
    - NotUnderAChat
    - NotWhileItChanges
    - OnlyWhatCanBeSavedGoes
    - TriedOnceAWeek
    - NeverStuck
  broke: []
  unchecked: []
---
# Clearing up worktrees that no chat has

A worktree whose chat was deleted while it had work is [kept](own-copies.md). When nothing
changes in it for a week, Nessa removes it the way a person would, so it can
[come back](removed-copies.md).

```mermaid
stateDiagram-v2
    [*] --> Kept
    Kept --> Counting: Nessa writes down since when
    Counting --> Counting: a week is over, but a file is newer, so the week counts from that file
    Counting --> Kept: the clock was set back
    Counting --> Clears: a week is over, nothing is newer, and it is turned on
    Counting --> Counting: a week is over, but another chat was given it, so a new week begins
    Clears --> Counting: it can't be saved whole, so it is tried again in a week
    Clears --> Counting: something changed, or it was given to another chat, meanwhile
    Clears --> Removed: saved, and gone
    Removed --> Kept: brought back
```

One time in the kept record decides. It is empty when a worktree becomes kept and when one comes
back, and the next look fills it in. So a worktree from before this was built also gets a whole
week first.

The files are looked at only when the week is over. A worktree in use costs one reading of its
folder a week, and not one every 30 seconds.

Removing moves the folder out of its place and saves what is there then. After that, Nessa looks once
more at the newest change and at who was given the folder. If either is new, the folder goes back. This also
covers files that are not saved, such as those Git ignores. What is left is the moment between this
second look and the removal.

## Rules

| Rule | Meaning |
| --- | --- |
| `NothingLost` | What was there last, and Git would take, is saved before the worktree goes. |
| `OnlyWhenOn` | Nessa starts to clear one only while that is turned on. |
| `OnlyWhatIsOld` | Nothing in it changed for a week. One that came back was built then, so all of it is new. |
| `NotUnderAChat` | A folder that another chat or project was given is not cleared. |
| `NotWhileItChanges` | A folder that something changed or began to use during the save stays. |
| `OnlyWhatCanBeSavedGoes` | One that can't be saved whole stays. |
| `TriedOnceAWeek` | One that can't be saved is not tried again for a week. |
| `NeverStuck` | A time ahead of the clock is counted anew, and a week that is over leads somewhere. A file that keeps changing can still keep it forever. |

## Scenario

One worktree over four days, with a week of two. Anyone may write in it, work in it, remove it, bring it
back or turn this on and off at any time. The clock can go back. Nessa can stop between the look
and the removal. Removing is one step here; its own steps are in
[Removing a kept worktree](removed-copies.md).

## Negative controls

| Control | Breaks |
| --- | --- |
| Remove without saving what is there now | `NothingLost` |
| Don't ask whether it is turned on | `OnlyWhenOn` |
| Don't look for a newer change | `OnlyWhatIsOld` |
| Don't ask whether a chat works in it | `NotUnderAChat` |
| Don't look again before it goes | `NotWhileItChanges` |
| Let one go that can't be saved | `OnlyWhatCanBeSavedGoes` |
| Try again at once after it can't be saved | `TriedOnceAWeek` |
| Never count anew when the clock went back | `NeverStuck` |

Every rule is broken by its control.
