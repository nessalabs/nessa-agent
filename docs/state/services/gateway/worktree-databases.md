---
id: gateway-worktree-databases
title: A worktree's own databases
kind: statechart
status: implemented
parent: gateway
summary: A chat's new worktree gets its own copy of each SQLite database that
  Git ignores in the project, whole or not at all, before its setup and its
  agent begin.
sources:
  - design/features/gateway/worktree-databases.md
  - crates/nessa-away/src/application/own_copies.rs
  - crates/nessa-away/src/application/own_copies/databases.rs
  - crates/nessa-away/src/infrastructure/worktrees/databases.rs
  - crates/nessa-away/src/infrastructure/worktrees/ignored_files.rs
sourceRevision: "6b1676fd684be5dcc3161973cb8ef1f53ea393f2"
diagramLinks: {}
model:
  spec: tla/services/gateway/WorktreeDatabases.tla
  config: tla/services/gateway/WorktreeDatabases.cfg
modelCheck:
  sourceRevision: "6b1676fd684be5dcc3161973cb8ef1f53ea393f2"
  checker: tlc-1.7.4
  date: 2026-12-31T15:18:48.424Z
  config: tla/services/gateway/WorktreeDatabases.cfg
  modelDigest: e804b45fb95a1bace5f13d91a4b894facd337644e56ea1954d553119fe183fe0
  states: 97
  held:
    - TypeOK
    - NeverTheirDatabase
    - NoHalfCopy
    - SaidWhatIsMissing
    - NoFileWithoutAWord
  broke: []
  unchecked: []
---
# A worktree's own databases

Two chats that change one database break each other's work. So each chat's
worktree has copies of its own, made while the worktree is made.

```mermaid
stateDiagram-v2
    state "Folder made, .env files name its own places" as Made
    state "Copying" as Copying
    state "Each database copied or missing" as Settled
    state "Setup and agent begin" as Ready
    [*] --> Made
    Made --> Copying: a database is found that Git ignores
    Made --> Settled: none is found
    Copying --> Settled: each is whole, failed, or the time is up
    Settled --> Ready: what is there and what is missing is kept
    Settled --> [*]: it can't be kept, so the folder goes
    Copying --> [*]: Nessa stops, and the folder goes
```

A copy is made beside the worktree and moved in when it is whole. A failed one leaves
nothing. The agent is told before its first turn which databases are its own and which are missing.

## Rules

| Rule | Meaning |
| --- | --- |
| `NeverTheirDatabase` | While the agent works, the addresses in the worktree's `.env` files name its own places, also for a missing copy. A file whose addresses can't is left out. |
| `NoHalfCopy` | A database in the worktree is whole, and none is being copied while the agent works. |
| `SaidWhatIsMissing` | The agent works only after it was told how each database stands, and which `.env` file was left out. |
| `NoFileWithoutAWord` | A copy is there exactly when it is written down as copied. |

## Scenario

One chat with two databases and an `.env` file that can or can't name the worktree. Each copy can end whole or fail, the time can run out in
between, what was done can fail to be kept, and Nessa can stop while the folder is made. The
chat takes turns and is deleted.

## Negative controls

| Control | Breaks |
| --- | --- |
| Take the `.env` files as they are | `NeverTheirDatabase` |
| Copy straight to the place | `NoHalfCopy` |
| Begin while copies are still made | `SaidWhatIsMissing` |
| Say nothing about a file that was left out | `SaidWhatIsMissing` |
| Say nothing about a failed copy | `SaidWhatIsMissing` |
| Leave the files when what was done can't be kept | `NoFileWithoutAWord` |
