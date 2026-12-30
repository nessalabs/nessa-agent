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
  - crates/nessa-away/src/infrastructure/copy_records.rs
  - design/features/gateway/worktree-list.md
sourceRevision: "2f9a70ff79d9a67803c8760e008614ed3de650ff"
diagramLinks: {}
model:
  spec: tla/services/gateway/RemovedCopies.tla
  config: tla/services/gateway/RemovedCopies.cfg
---
# Removing a kept worktree and bringing it back

A worktree whose chat was deleted while it had work is [kept](own-copies.md). A person can
remove it. Nessa saves what is in it first, so it can come back.

```mermaid
stateDiagram-v2
    [*] --> Kept
    Kept --> Kept: it can't be saved whole
    Kept --> Saved: every open change is in a commit
    Saved --> Kept: something changed meanwhile
    Saved --> Clears: still the same, the kept record goes
    Clears --> Removed: the folder is gone
    Removed --> Comes: brought back
    Comes --> Kept: the folder is whole, the kept record is back
    Comes --> Clears: it failed, or Nessa stopped
```

Two records say where a worktree stands. The kept record says that its folder is what counts.
The removed record says what was saved, and whether a folder may be left to clear. With both,
the folder counts and what was saved goes. With the removed record alone, what was saved
counts, and a folder that is left is cleared.

So the kept record goes before the first file does, and comes back after the last one. When
Nessa stops at any step, it looks at the two records again: within 30 seconds after it
starts, and before anything else is done with that worktree.

## Rules

| Rule | Meaning |
| --- | --- |
| `NothingLost` | The newest work is in the folder while it is kept, and in what was saved after. |
| `NeverForgotten` | One of the two records is always there. |
| `OnlyWhatCanBeSavedGoes` | A worktree that can't be saved whole keeps its folder. |
| `NothingIsLeftBehind` | Once it says the folder is clear, nothing of it is left. |
| `NeverStuck` | Every step but the last has a next one, also after a stop. |

## Scenario

One kept worktree that can or can't be saved whole. Somebody may write in it at any time while
it is kept. Nessa may stop after any step. A folder goes and comes in two parts, so a stop can
leave half of it. Comparing the folder with what was saved and letting go of the kept record is
one step in the model. In the code a write in that moment is lost, see
[the feature](../../../../design/features/gateway/worktree-list.md).

## Negative controls

| Control | Breaks |
| --- | --- |
| Clear without comparing again | `NothingLost` |
| Clear before the kept record goes | `NothingLost` |
| Bring the kept record back before the folder is whole | `NothingLost` |
| Let go of the kept record without what was saved | `NeverForgotten` |
| Save what can't be saved whole | `OnlyWhatCanBeSavedGoes` |
| Say the folder is clear without clearing it | `NothingIsLeftBehind` |
| Leave a half folder alone after a stop | `NeverStuck` |

Every rule is broken by its control.
