---
id: gateway-set-back-database
title: Setting a worktree's database back
kind: statechart
status: implemented
parent: gateway
summary: A person sets a chat's own copy of a database back to what the project
  has now. It happens between turns, whole or not at all, and the agent knows
  before it works again.
sources:
  - design/features/gateway/worktree-databases.md
  - crates/nessa-away/src/application/own_copies/databases.rs
  - crates/nessa-conversation/src/application/service/creating/chat_databases.rs
  - crates/nessa-databases/src/infrastructure/file.rs
sourceRevision: "49c4bffaa8d28da972712fe8bf2d50d8548de554"
diagramLinks: {}
model:
  spec: tla/services/gateway/SetBackDatabase.tla
  config: tla/services/gateway/SetBackDatabase.cfg
modelCheck:
  sourceRevision: "49c4bffaa8d28da972712fe8bf2d50d8548de554"
  checker: tlc-1.7.4
  date: 2026-12-31T17:37:47.755Z
  config: tla/services/gateway/SetBackDatabase.cfg
  modelDigest: 67d4de7e21d3c2bd80a8fcda2f122451b4c05418be06af81e515bc2725bcddc5
  states: 270
  held:
    - TypeOK
    - NotWhileItWorks
    - TheAgentKnows
    - NeverHalf
    - DoneIsDone
    - WordOfAFile
  broke: []
  unchecked: []
---
# Setting a worktree's database back

A chat has [copies of its own](worktree-databases.md) of the project's SQLite
databases. A person can set one back to what the project has now, or try again
for one that is missing.

```mermaid
stateDiagram-v2
    state "The chat's own data" as Theirs
    state "A new copy is made aside" as Copies
    state "Kept: it is going back" as Word
    state "The project's data" as Back
    [*] --> Theirs
    Theirs --> Theirs: asked while a turn works, refused
    Theirs --> Copies: asked between turns
    Copies --> Theirs: no copy, refused
    Copies --> Word: the copy is whole
    Word --> Theirs: it doesn't land, refused
    Word --> Back: it lands in one transaction
    Back --> Theirs: the agent is told, and works on
```

No turn begins from the ask to the answer. The word is kept before the file changes. So when Nessa
stops in between, the agent is told that the database may have been set back.

A person who asks for a missing copy has agreed to lose nothing. When a program of the chat has made the
file by then, it stays and the ask is refused. The place is looked at again right before the copy lands.
Nothing beside it is deleted: a journal without its database refuses the ask too.

## Rules

| Rule | Meaning |
| --- | --- |
| `NotWhileItWorks` | Nothing is set back while the chat's agent works. |
| `TheAgentKnows` | The agent works only after it was told of each time its data was replaced. |
| `NeverHalf` | The file holds the data from before or the project's, never a part of both. |
| `NothingLostUnasked` | Data the chat made is replaced only after the person agreed to lose it. |
| `DoneIsDone` | The person is told it is done only when that is written down. |
| `WordOfAFile` | A database that is called copied or set back is there. |

## Scenario

One chat with one database, there or missing. It is set back twice, with turns in between. A program that
the agent left running can make the missing file at any moment. Each step can fail, and Nessa can stop at any moment.

## Negative controls

| Control | Breaks |
| --- | --- |
| Let a turn begin while a database is set back | `NotWhileItWorks` |
| Write it down only after the file has changed | `TheAgentKnows` |
| Say the same words each time | `TheAgentKnows` |
| Write into the file without a transaction | `NeverHalf` |
| Say it is done before that is kept | `DoneIsDone` |
| Call it set back when it didn't land | `WordOfAFile` |
| Put a missing copy over what is there by then | `NothingLostUnasked` |
