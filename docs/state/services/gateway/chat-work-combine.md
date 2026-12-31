---
id: gateway-chat-work-combine
title: Let a chat's agent combine its work
kind: statechart
status: implemented
parent: gateway
summary: When a chat and its project changed the same lines, the chat's agent
  combines both versions in the chat's worktree, and Nessa adds the result only
  when nothing is left open.
sources:
  - design/features/gateway/chat-work-combine.md
  - crates/nessa-away/src/application/own_copies/work.rs
  - crates/nessa-away/src/application/own_copies/combine.rs
  - crates/nessa-conversation/src/application/service/creating/chat_work.rs
  - crates/nessa-conversation/src/application/service/creating/combining.rs
sourceRevision: "c4a3dcf113acf91f4576ff2f44404dc189c32058"
diagramLinks: {}
model:
  spec: tla/services/gateway/ChatWorkCombine.tla
  config: tla/services/gateway/ChatWorkCombine.cfg
modelCheck:
  sourceRevision: "c4a3dcf113acf91f4576ff2f44404dc189c32058"
  checker: tlc-1.7.4
  date: 2026-12-31T11:24:58.696Z
  config: tla/services/gateway/ChatWorkCombine.cfg
  modelDigest: 0f9515101a9f371d3b7a6115c1139d503748608d7ff47f5d9726159a8214b7c1
  states: 1116
  held:
    - TypeOK
    - MarksStayOut
    - OpenFilesAreRead
    - OnlyTheAskedTurnAdds
    - OneAskForAPress
    - NothingIsLeftOut
    - AlwaysAWayOn
    - NoWaitForNothing
  broke: []
  unchecked: []
---
# Let a chat's agent combine its work

[Adding a chat's work](chat-work.md) stops when the target changed the same thing. Then
Nessa brings the target into the chat's own branch, and asks the chat's agent to combine
both versions there.

```mermaid
stateDiagram-v2
    state "Both versions in the chat's folder" as Taken
    state "Asked, not over" as Asked
    state "Combined" as Combined
    state "Still open" as Open
    state "On the target" as Landed
    [*] --> Taken: a press on Add finds a clash
    Taken --> Asked: one message to the chat
    Taken --> Open: the message was not taken
    Asked --> Combined: the turn ended well, no mark is left
    Asked --> Open: the turn failed or was stopped, or a mark is left
    Combined --> Landed: by itself, or with a press
    Combined --> Taken: a press finds a new clash
    Open --> Asked: a press asks again
```

"By itself" needs five things: the turn that was asked is the last one in the chat, no person
wrote since the press to any chat that shares the folder, each of the files had marks, no mark
is left, and the target has no new clash. Nessa tries once. A try that adds nothing leaves the
rest to a press. A file that one side
deleted, or a picture, has no marks. There the agent may have ended its turn with a
question, so the person reads the answer and presses.

## Rules

| Rule | Meaning |
| --- | --- |
| `MarksStayOut` | A mark never reaches the target. |
| `OpenFilesAreRead` | A file without marks lands only after its turn ended well, and with a press. |
| `OnlyTheAskedTurnAdds` | Nessa adds by itself only after the turn it asked for, when that ended well and nothing was written since. |
| `OneAskForAPress` | The agent is never asked more often than the person pressed. |
| `NothingIsLeftOut` | Work lands only on a target it doesn't clash with. |
| `AlwaysAWayOn` | Until it landed, the person can press, or a turn is under way. |
| `NoWaitForNothing` | While the card says that Nessa will add it, Nessa can add it or find out that it can't. |

## Scenario

One chat, one target that clashes in each of the ways Git tells apart, and three presses. The
message can get lost, the agent can write its commit again, the turn can end well or badly with
or without marks left, the person can write while it runs or later and edit the files, and the target can move once with a new clash. Undo is left out: it is
the same as for [other work](chat-work.md).

## Negative controls

| Control | Breaks |
| --- | --- |
| Take a turn that ended well for a finished job | `MarksStayOut` |
| Look for marks only | `OpenFilesAreRead` |
| Add a file without marks by itself | `OpenFilesAreRead` |
| Add by itself after a later message | `OnlyTheAskedTurnAdds` |
| Add by itself after the turn failed | `OnlyTheAskedTurnAdds` |
| Ask again by itself when the turn failed | `OneAskForAPress` |
| Leave the project's new changes out | `NothingIsLeftOut` |
| Wait for an answer that was never asked for | `AlwaysAWayOn` |
| Forget the clash when the agent writes its commit again | `MarksStayOut` |
| Keep waiting after a try that added nothing | `NoWaitForNothing` |
