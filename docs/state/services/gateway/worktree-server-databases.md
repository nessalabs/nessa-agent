---
id: gateway-worktree-server-databases
title: A worktree's own Postgres databases
kind: statechart
status: implemented
parent: gateway
summary: A chat's new worktree gets its own copy of each Postgres database on
  this computer that the project names, and the copy goes with the worktree.
sources:
  - design/features/gateway/worktree-server-databases.md
  - crates/nessa-away/src/application/server_copies.rs
  - crates/nessa-away/src/application/own_copies.rs
  - crates/nessa-databases/src/infrastructure/server_copy.rs
  - crates/nessa-databases/src/infrastructure/server_tools.rs
  - crates/nessa-databases-core/src/server_address.rs
sourceRevision: "60a61b0833210b15de0c70a454147a69b661c03d"
diagramLinks: {}
model:
  spec: tla/services/gateway/WorktreeServerDatabases.tla
  config: tla/services/gateway/WorktreeServerDatabases.cfg
modelCheck:
  sourceRevision: "60a61b0833210b15de0c70a454147a69b661c03d"
  checker: tlc-1.7.4
  date: 2026-12-31T23:07:12.797Z
  config: tla/services/gateway/WorktreeServerDatabases.cfg
  modelDigest: 4525905b8aefbb40df3606f6b887b879a595222f787d91f150c1396dea815947
  states: 440
  held:
    - TypeOK
    - NeverTheirDatabase
    - TheirsStays
    - NoHalfCopy
    - NothingIsLeftUnlisted
    - SaidWhatIsMissing
    - CopiedIsThere
  broke: []
  unchecked: []
---
# A worktree's own Postgres databases

A chat's worktree has [copies of the project's SQLite files](worktree-databases.md).
A Postgres database lives in a server, so its copy lives there too, under a
name of its own, and has to be dropped when the worktree goes.

```mermaid
stateDiagram-v2
    state "Folder made, .env files name the copy" as Made
    state "The copy's name is on the list" as Listed
    state "Made under another name" as Aside
    state "The copy has its name" as Whole
    state "No copy, and the agent is told why" as Missing
    state "Worktree gone, name still listed" as Left
    [*] --> Made
    Made --> Listed: written down first
    Listed --> Aside: the server copies, or pg_dump does
    Listed --> Missing: the name is taken, so it leaves the list
    Aside --> Whole: renamed when it is whole
    Aside --> Missing: failed, or the time is up
    Whole --> Left: the worktree goes
    Missing --> Left: the worktree goes
    Left --> [*]: dropped, then off the list
    Left --> Left: the server is off, tried again later
```

The address in the worktree names the copy from the start, also when no copy could be made. So a
copy that is missing gives an error, and never the person's own data.

## Rules

| Rule | Meaning |
| --- | --- |
| `NeverTheirDatabase` | The agent works only where the address names the copy, or the file with it was left out. |
| `TheirsStays` | The project's database, and one that was there before by the copy's name, are never dropped or replaced. |
| `NoHalfCopy` | A database by the copy's name is a whole one. |
| `NothingIsLeftUnlisted` | Each database Nessa made is on its list, so it can be dropped later. |
| `SaidWhatIsMissing` | The agent is told whether there is a copy before it works. |
| `CopiedIsThere` | A copy that is called copied is there. |

## Scenario

One chat with one database, whose worktree is made twice. A stranger's database may have the copy's name. The server goes
off and on, each step can fail, and the agent can make a missing database itself. Not in the model: a try that ends before the
server said whether the name is taken. The name then counts as Nessa's, since its letters come from a folder that is named by chance.

## Negative controls

| Control | Breaks |
| --- | --- |
| Leave the project's address when there is no copy | `NeverTheirDatabase` |
| Replace a database that isn't on the list | `TheirsStays` |
| Keep a taken name on the list | `TheirsStays` |
| Make the copy under its own name | `NoHalfCopy` |
| Make the copy before its name is written down | `NothingIsLeftUnlisted` |
| Forget a name while its database is there | `NothingIsLeftUnlisted` |
| Begin before it is known what is missing | `SaidWhatIsMissing` |
| Drop the copy of a worktree that is there | `CopiedIsThere` |
