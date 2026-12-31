---
id: gateway-own-copies
title: A chat's own copy of its project
kind: statechart
status: implemented
parent: gateway
summary: A chat's own copy goes when its chat is gone and nothing in it would be
  lost. Otherwise it stays, and Nessa keeps knowing where it is.
sources:
  - crates/nessa-away/src/application/own_copies.rs
  - crates/nessa-away/src/infrastructure/worktrees.rs
  - crates/nessa-away/src/infrastructure/copy_records.rs
  - design/features/gateway/chat-base.md
sourceRevision: "3e4d5684ab0f0e2613c54f552f8188efe00ca3b6"
diagramLinks: {}
model:
  spec: tla/services/gateway/OwnCopies.tla
  config: tla/services/gateway/OwnCopies.cfg
modelCheck:
  sourceRevision: "3e4d5684ab0f0e2613c54f552f8188efe00ca3b6"
  checker: tlc-1.7.4
  date: 2026-12-31T00:18:13.382Z
  config: tla/services/gateway/OwnCopies.cfg
  modelDigest: 8a4dc03a9bde3b1b30f53f5c3530c7318b3ea1c39d50bba272e698d0a710f859
  states: 79
  held:
    - TypeOK
    - NothingLost
    - NeverForgotten
    - KeptStays
    - UnusedCopyGoes
  broke: []
  unchecked: []
---
# A chat's own copy of its project

A chat can work in a Git worktree of its own. `OwnCopies` owns that folder from the
moment before it is made until it is gone. A chat's copy has a record under the chat.
A folder that stays after its chat has one in the list of kept copies instead, so the
chat no longer has a folder of its own. When nobody chose,
[the gateway decides](place-by-itself.md) whether a chat gets one.

```mermaid
stateDiagram-v2
    [*] --> Making: a chat asks for its own copy
    Making --> Made: the folder and the branch are there
    Making --> [*]: it was never finished, so all of it is undone
    Made --> Kept: the chat is gone and the folder holds work
    Made --> [*]: the chat is gone and nothing would be lost
    Kept --> [*]: a person removed it
```

The keeper looks every 30 seconds. "The chat is gone" means that it was deleted, or
that Nessa doesn't know it: its making failed, or the chats' store was reset.

A folder holds work when one of these is true:

- A file has a change that no commit has, also when Git was told not to look at that
  file. Files Git ignores don't count.
- It is on a commit that no branch or tag has.
- Another repository is inside it, also in a folder Git ignores: a submodule folder
  with anything in it, a clone or another worktree. Nessa doesn't run Git in there, so it doesn't
  ask whether that repository's commits are also somewhere else.
- Git has not finished something in it, such as a rebase, which can hold changes that
  no file and no branch shows. Nessa knows the names Git's own folder for a worktree has
  when nothing is going on, and takes any other name as unfinished.
- Not all of it can be read, or an earlier removal stopped halfway.

A commit that was replaced, by an amend for example, or that was left behind by going
back to a branch, doesn't count. Git keeps it for a while but shows it nowhere.

A person can go on working in the folder of a `Kept` one, so it doesn't go when they commit. The
record goes once the folder has, when a person removes it in Settings, or when nothing in it
[changed for a week](old-worktrees.md). [Removed worktrees](removed-copies.md) says how that saves
the work first. A folder Nessa can't look at,
such as one without permission, counts as still there.

The branch stays when the chat was deleted. When Nessa doesn't know the chat, the
branch goes too, but only if another branch or tag has every commit on it.

The rules it has to keep are in
[a chat that starts from a branch](../../../../design/features/gateway/chat-base.md).

## Rules

| Rule | Meaning |
| --- | --- |
| `NothingLost` | Nessa never removes a folder that holds work, or a branch with commits that nothing else has. |
| `NeverForgotten` | A folder that is still there always has its record. |
| `KeptStays` | The step that removes unused copies never takes a kept one. [Clearing up](old-worktrees.md) and a person do, after saving it. |
| `UnusedCopyGoes` | A copy whose chat is gone always has a step that ends it or marks it as kept. |

## Order

| Step | What was written down before it | If Nessa stops after it |
| --- | --- | --- |
| Make the folder | The record, as `Making` | Undone at the next look |
| Put it in the list of kept copies | An audit event with the reason | Put there at the next look |
| End the chat's record | The kept copy | The next look finds the kept copy and only ends the chat's record |
| Remove the folder | Nothing, since the record is still there | The next look finds no folder and ends the record |
| End the record | An audit event | Nothing is left to do |

## Scenario

One chat and one copy. The chats' store can be reset at any moment. The agent or a
person can write and commit in the folder between any two steps, also between the
keeper's look and the removal: Nessa never forces it, so Git looks again itself and
refuses. Git's own look finds changed and new files. An unfinished rebase, or a
repository in a folder Git ignores, has only Nessa's look, right before the removal.

## Negative controls

| Control | Breaks |
| --- | --- |
| Forget a copy that stays | `NeverForgotten` |
| Remove the folder without looking again | `NothingLost` |
| Take back a whole copy like a half made one | `NothingLost` |
| Delete the branch without looking at its commits | `NothingLost` |
| Look at a kept copy as if it were not kept | `KeptStays` |
| Leave a copy that no chat came to alone | `UnusedCopyGoes` |
