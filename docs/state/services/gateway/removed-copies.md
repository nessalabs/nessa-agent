---
id: gateway-removed-copies
title: Removing a kept worktree and bringing it back
kind: statechart
status: implemented
parent: gateway
summary: What is in a kept worktree is saved before its folder goes, and it can
  come back as it was.
sources:
  - crates/nessa-away/src/application/own_copies/removed.rs
  - crates/nessa-away/src/infrastructure/worktrees/removed.rs
  - crates/nessa-away/src/infrastructure/worktrees/same_files.rs
  - crates/nessa-away/src/infrastructure/copy_records.rs
  - design/features/gateway/worktree-list.md
sourceRevision: "284e09f26cd985f026cce6456cefc2c73b9413cd"
diagramLinks: {}
model:
  spec: tla/services/gateway/RemovedCopies.tla
  config: tla/services/gateway/RemovedCopies.cfg
modelCheck:
  sourceRevision: "284e09f26cd985f026cce6456cefc2c73b9413cd"
  checker: tlc-1.7.4
  date: 2026-12-31T23:56:56.090Z
  config: tla/services/gateway/RemovedCopies.cfg
  modelDigest: 1c09f35249b62d7c1c7dc5d70505fc32832477fde0e743a75bc7f9de55c119e8
  states: 172
  held:
    - TypeOK
    - NothingLost
    - OnlyOneIsWhole
    - NeverForgotten
    - OnlyWhatCanBeSavedGoes
    - NothingIsLeftBehind
    - NeverStuck
  broke: []
  unchecked: []
---
# Removing a kept worktree and bringing it back

A worktree whose chat was deleted while it had work is [kept](own-copies.md). A person can
remove it, and Nessa does [after a week](old-worktrees.md). It saves what is in it first, so it can come back.

```mermaid
stateDiagram-v2
    [*] --> Kept
    Kept --> Aside: moved to Nessa's own place, and Git is told
    Aside --> Kept: it can't be saved whole, it changed while Nessa removed it by itself, or Nessa stopped
    Aside --> Saved: a folder built from what was saved is the same
    Saved --> Kept: Nessa stopped
    Saved --> Clears: the kept record goes
    Clears --> Removed: Nessa's own place is empty
    Removed --> Comes: brought back, built in Nessa's own place
    Comes --> Kept: whole, the kept record is back, moved home, and Git is told
    Comes --> Clears: it failed, something is in its place, or Nessa stopped
```

Two records and one place say where a worktree stands. With a kept record the worktree is whole:
in its folder, or in Nessa's own place, from where it moves home. Without one, what was saved
counts, and whatever is in Nessa's own place is cleared.

Nessa never clears or fills the worktree's own folder. It only moves a whole one out or in, and
never onto something else. When something else is there, the worktree waits in Nessa's place,
and can be removed from there.

Moving the folder and telling Git where it is are two steps, and only the first one decides
where the worktree is. Until Git knows it is home, what was saved stays.

When Nessa stopped before it wrote down that the worktree was saved, what it had built to compare
and what it had saved so far go first, and the worktree moves home after that. So a worktree that
is home without a removed record has nothing left to clear.

After a stop Nessa looks at the records and the place again: within 30 seconds after it starts,
and before anything else is done with that worktree.

## Rules

| Rule | Meaning |
| --- | --- |
| `NothingLost` | With a kept record the worktree is whole somewhere, and without one the newest work was saved. |
| `OnlyOneIsWhole` | It is never in both places. |
| `NeverForgotten` | One of the two records is always there. |
| `OnlyWhatCanBeSavedGoes` | A worktree that can't be saved whole keeps its record. |
| `NothingIsLeftBehind` | Once it says the place is clear, nothing is left there. |
| `NeverStuck` | Every step but the last has a next one, also after a stop, unless something else is in its folder. |

## Scenario

One kept worktree that can or can't be saved whole. Somebody may write in it at any time while
it is in its folder, and may put something else there while it is not. Nessa may stop after any
step. The folder is cleared and built in two parts, so a stop can leave half of it. A move is
one step, and Git learns of it in the next. Whether it can be saved whole is one fact in the model; in the code it is what the
comparison found, see [the feature](../../../../design/features/gateway/worktree-list.md).

## Negative controls

| Control | Breaks |
| --- | --- |
| Save an older state than the folder has | `NothingLost` |
| Clear before the kept record goes | `NothingLost` |
| Bring the kept record back before the folder is whole | `NothingLost` |
| Go home and leave the other folder there | `OnlyOneIsWhole` |
| Let go of the kept record without what was saved | `NeverForgotten` |
| Save what can't be saved whole | `OnlyWhatCanBeSavedGoes` |
| Say the folder is clear without clearing it | `NothingIsLeftBehind` |
| Leave the folder aside after a stop | `NeverStuck` |
| Never tell Git again where the folder is | `NeverStuck` |

Every rule is broken by its control.
