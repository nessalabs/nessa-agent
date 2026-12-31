---
id: gateway-thread-places
title: Where a chat's threads work
kind: statechart
status: implemented
parent: gateway
summary: A thread gets its own worktree and branch when everything in the folder
  of the chat that starts it is committed. Otherwise it works in that folder.
sources:
  - crates/nessa-conversation/src/application/service/creating/other_machines.rs
  - crates/nessa-conversation/src/application/service/creating/identity.rs
  - crates/nessa-away/src/application/own_copies/by_itself.rs
  - design/features/gateway/thread-branches.md
sourceRevision: "9da1566cf9b0b8d09be379db0fd8b5ebe1aa9e7e"
diagramLinks: {}
model:
  spec: tla/services/gateway/ThreadPlaces.tla
  config: tla/services/gateway/ThreadPlaces.cfg
modelCheck:
  sourceRevision: "9da1566cf9b0b8d09be379db0fd8b5ebe1aa9e7e"
  checker: tlc-1.7.4
  date: 2026-12-31T04:33:10.247Z
  config: tla/services/gateway/ThreadPlaces.cfg
  modelDigest: a8b9513a7a111cdcd1f8c6bcaa94d106dc9638d2b3829f1dc67d345f04fe925f
  states: 318
  held:
    - TypeOK
    - FoundWhereItWorks
    - ItsFolderIsThere
    - NothingLeftOut
    - OnlyWhenWanted
    - NoWorkIsCleared
    - NothingStaysBehind
    - AlwaysStarts
  broke: []
  unchecked: []
---
# Where a chat's threads work

A chat can start threads, and those can start more. Each one that changes files should have
a folder of its own, so that two of them can't overwrite each other.

```mermaid
stateDiagram-v2
    [*] --> Looks: a chat starts a thread in a project
    Looks --> Beside: the project has it off
    Looks --> Beside: something is open in that chat's folder, or it can't tell
    Looks --> Made: everything there is committed
    Made --> InItsOwn: the chat may still start it
    Made --> [*]: it may not any more, and the worktree is cleared
    Beside --> [*]
    InItsOwn --> [*]
```

- `InItsOwn`: a worktree on a new branch, from the last commit in the folder of the chat that
  started it.
- `Made`: the worktree is there, and the thread isn't yet. Cleaning up leaves it alone.
- `Beside`: that chat's folder, together with it.

[Where a chat works when nobody says](place-by-itself.md) owns how Nessa looks, and what
happens when it stops halfway.

A thread's folder is the nearest one going up: its own, else that of the chat that started
it, and so on, up to the project's folder. It is settled when the thread starts. Turning the
setting on or off later changes only new threads.

Whether the chat may start a thread now is asked before its worktree is made and again after.
When the answer has turned to no meanwhile, because its turn was stopped or it has too many
threads, the thread isn't there and its new worktree is cleared. Once the thread is saved it
counts as open here, also when its agent can't start. Its worktree then stays with its chat.

A project that stands for one on another computer always has the setting off. A chat moves
between computers with one folder, so the work of its threads has to be in it. The project that a thread sent to another
computer gets there has it off too.

## Rules

| Rule | Meaning |
| --- | --- |
| `FoundWhereItWorks` | Going up from a chat finds the folder it has worked in since it started. |
| `ItsFolderIsThere` | The folder of a chat that is open is never gone. |
| `NothingLeftOut` | A thread gets its own worktree only when nothing was open where it begins. |
| `OnlyWhenWanted` | No thread gets one while the project has it off. |
| `NoWorkIsCleared` | A worktree with open work stays. |
| `NothingStaysBehind` | A thread that was refused leaves no worktree. |
| `AlwaysStarts` | A thread is never refused because of this. |

## Scenario

A chat that leads a project, a thread it started, and a thread of that thread. Any of them
edits or commits in its folder at any time, the setting changes at any time, and each can end
once the threads it started have ended. A thread can be refused while its worktree is made. The model leaves out what counts as open and how a worktree is made. The first has tests with real Git, the second its own page.

## Negative controls

| Control | Breaks |
| --- | --- |
| Look for a thread's worktree only at the first chat | `FoundWhereItWorks` |
| Start a worktree although something is open there | `NothingLeftOut` |
| Give a worktree in a project that doesn't want them | `OnlyWhenWanted` |
| End a chat before the threads that work in its folder | `ItsFolderIsThere` or `FoundWhereItWorks` |
| Clear a worktree with open work | `NoWorkIsCleared` |
| Clear a worktree before its thread is there | `ItsFolderIsThere` or `FoundWhereItWorks` |
| Refuse a thread and keep its worktree | `NothingStaysBehind` |
| Refuse a thread when it can't have a worktree | `AlwaysStarts` |

Every rule is broken by its control.
