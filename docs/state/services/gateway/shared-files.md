---
id: gateway-shared-files
title: A worktree that shares disk space
kind: statechart
status: implemented
parent: gateway
summary: A new worktree shares the files it has in common with the project's
  folder. Git checks each of them and writes the rest.
sources:
  - crates/nessa-away/src/infrastructure/worktrees.rs
  - crates/nessa-away/src/infrastructure/worktrees/shared_files.rs
  - crates/nessa-away/src/application/gateway_choice.rs
  - design/features/gateway/share-disk-space.md
sourceRevision: "4ecca38d0616e345e141da90e4903681950cef2b"
diagramLinks: {}
model:
  spec: tla/services/gateway/SharedFiles.tla
  config: tla/services/gateway/SharedFiles.cfg
modelCheck:
  sourceRevision: "4ecca38d0616e345e141da90e4903681950cef2b"
  checker: tlc-1.7.4
  date: 2026-12-30T16:49:13.857Z
  config: tla/services/gateway/SharedFiles.cfg
  modelDigest: aaffa17e0a358734ca273891e03b22483fa7f70024524c6649f720b61288b67b
  states: 216
  held:
    - TypeOK
    - HoldsTheBranch
    - ProjectIsLeftAlone
    - NothingComesBack
    - SharesOnlyWhenAsked
    - EndsOnlyWhenLate
    - AlwaysGoesOn
  broke: []
  unchecked: []
---
# A worktree that shares disk space

A worktree is a second folder of the same repository. Most of its files are the same as
in the project's folder. Some disks can keep such files once and give each folder its own
copy only when one of them changes: APFS on a Mac, and Btrfs and XFS on Linux. Nessa uses
that for the worktrees it makes for chats. [The copy's own page](own-copies.md) says what
happens around it.

```mermaid
stateDiagram-v2
    [*] --> Shares: sharing is on
    [*] --> Writes: sharing is off
    Shares --> Checks: every file was tried, or the disk can't share
    Checks --> Writes: each shared file was compared
    Writes --> Made: Git wrote what was missing or different
    Shares --> Clears: too late, once the file at hand is done
    Checks --> Clears: too late
    Writes --> Clears: too late
    Made --> [*]
    Clears --> [*]: the folder and its branch are gone
```

Only a file that both folders list as the same is shared. What the project's folder
really holds can be different, because someone may be editing it. So Git reads every
shared file, compares it with the branch byte for byte, and writes it again when it differs.
The project's folder is only ever read.

Git can also change a file as it writes it: other line endings, a filter such as Git LFS, or
an ID in the text. `git status` calls such a file unchanged whichever form it has. So a file
that Git changes on the way is never shared, and comparing uses the bytes as they are, not
the way Git would commit them.

A disk that says it can't share, or that is full, ends the sharing, and so do 32 files in a
row that could not be shared. One such file alone is left to Git. Git then writes what is
missing, as it does without sharing.

Whether to share is read once, when the worktree is made. Turning it on or off changes
no worktree that is there.

## Rules

| Rule | Meaning |
| --- | --- |
| `HoldsTheBranch` | A worktree that is ready holds the branch's files, whatever the folder held. |
| `ProjectIsLeftAlone` | What a chat writes in its worktree never changes the project's folder. |
| `NothingComesBack` | Nothing is still being shared into a folder that was cleared. |
| `SharesOnlyWhenAsked` | Nothing is shared while it is off. |
| `EndsOnlyWhenLate` | A disk that can't share is no reason to give up. Only the time limit is. |
| `AlwaysGoesOn` | Every step but the last has a next one. |

## Scenario

One worktree with two files. A person may edit the project's folder at any time, so a file
that is shared can hold what the branch has, something that Git would commit as the same, or
something else. Sharing is turned on or off at any time. The disk can share or can't. The
time runs out at any step. The chat writes in its worktree once that is made.

## Negative controls

| Control | Breaks |
| --- | --- |
| Trust a shared file without reading it | `HoldsTheBranch` |
| Compare a shared file as Git would commit it | `HoldsTheBranch` |
| Give both folders the same file | `ProjectIsLeftAlone` |
| Clear the folder while files are still being shared | `NothingComesBack` |
| Share although it is turned off | `SharesOnlyWhenAsked` |
| Give up when the disk can't share | `EndsOnlyWhenLate` |
| Wait for the disk to share every file | `AlwaysGoesOn` |

Every rule is broken by its control.
