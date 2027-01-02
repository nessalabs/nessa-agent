---
id: desktop-workspace-chat-base-choice
title: Choose where a new chat works
kind: statechart
status: implemented
parent: desktop-workspace
summary: A person chooses the project's folder or a worktree before the first
  message, starting from their usual place. The choice can't change once a
  message may have reached the gateway.
sources:
  - src/desktop/workspace/model/chat-base.ts
  - src/desktop/workspace/application/usecases/chat-base.ts
  - src/desktop/workspace/adapters/store/base-commands.ts
  - src/desktop/workspace/adapters/store/session-commands.ts
  - design/features/desktop/chat-base-choice.md
sourceRevision: "511dfa89de2d1ba2c49dbe211cfa31886b5a99c8"
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ChatBaseChoice.tla
  config: tla/services/desktop/workspace/ChatBaseChoice.cfg
modelCheck:
  sourceRevision: "511dfa89de2d1ba2c49dbe211cfa31886b5a99c8"
  checker: tlc-1.7.4
  date: 2027-01-02T06:51:06.681Z
  config: tla/services/desktop/workspace/ChatBaseChoice.cfg
  modelDigest: c4aef7f21992abc7bc8dae385a8d82820c3747412a999ca14f657e616ddeff0d
  states: 584
  held:
    - TypeOK
    - ChatIsWhereShown
    - OnePlaceAsked
    - StartsInUsualPlace
    - LockHasReason
  broke: []
  unchecked: []
---
# Choose where a new chat works

A new chat works in the project's folder, or in a Git worktree of its own that starts
from a branch. The window owns the choice until the gateway has made the chat. From
then on the gateway owns it, and
[the copy's own page](../../gateway/own-copies.md) says what becomes of the worktree.

```mermaid
stateDiagram-v2
    [*] --> Usual: a new chat
    Usual --> Usual: the setting or the folder's branch changes
    Usual --> Open: a person picks a place
    Usual --> Reading: a message is sent, and the branches aren't read
    Reading --> Usual: the branches are read, or can't be, or the setting changes
    Usual --> Asked: a message is sent with the usual place
    Open --> Open: choose another place
    Open --> Asked: a message is sent with the place
    Asked --> Made: the gateway made the chat
    Asked --> Open: the gateway refused the place, and no other message is on its way
    Asked --> Unsure: no answer, or the app stopped
    Unsure --> Unsure: sent again with the same place
    Unsure --> Made: the gateway made the chat, or already had
    Made --> [*]
```

`Usual` is the place from the setting "New chats work in": the project's folder, or a
worktree from the branch that folder is on. Nothing is kept for the chat, so it is
worked out again each time. With an own worktree as the usual place, a message waits in
`Reading` until the branches are known, and goes on by itself after the answer, or at
once when the setting no longer needs them. When the branches can't be read, the message stays and the person can send it again. Before a
first message is asked for, a restart only means that the branches are read again.

Only the gateway's own refusal of the place opens the choice again: the folder is not a
repository, the branch is not there, the folder is on another branch, Git could
not make the worktree, or this gateway makes no worktrees. Any other failure leaves open whether the chat was made, so it is
`Unsure`.

A refusal doesn't open the choice while another message is on its way with the same
place. That message's own answer does.

After a restart the choice is `Unsure` while any message is still on its way, also when
an earlier one was refused.

`Unsure` stays `Unsure` after a later refusal. The first message may still arrive, and
then the chat works in the place that message named. The person can send again, or start
another chat.

In Simple mode nobody chooses. The first message leaves the place to
[the gateway](../../gateway/place-by-itself.md). For this page that is one more place: it
is asked for, held and refused like the others, except that the window shows nothing.

## Rules

| Rule | Meaning |
| --- | --- |
| `ChatIsWhereShown` | A chat that was made works in the place the window shows. |
| `OnePlaceAsked` | All messages on their way name the same place, the one that is shown. |
| `StartsInUsualPlace` | A chat nobody picked a place for is never asked for in the project's folder while own worktree is the usual place, unless there is no branch. |
| `LockHasReason` | The choice is closed only while a message is on its way, or after one that got no answer. |

## Scenario

One new chat and up to three sends. A send can be made, refused or lost, its answer can
be lost, and it can arrive after the window gave up on it or the app started again. The
setting can change and the branches can be read at any time before a place is picked or
asked for. The model doesn't hold which branch is chosen or that a choice belongs to one
project: the unit tests hold those.

## Negative controls

| Control | Breaks |
| --- | --- |
| Choose again while a message is on its way | `ChatIsWhereShown` or `OnePlaceAsked` |
| Treat no answer as a refusal | `ChatIsWhereShown` or `OnePlaceAsked` |
| Let a refusal answer for an earlier message | `ChatIsWhereShown` or `OnePlaceAsked` |
| Open again while another message is on its way | `ChatIsWhereShown` or `OnePlaceAsked` |
| Forget the choice was sent when the app restarts | `ChatIsWhereShown` or `OnePlaceAsked` |
| Stay locked after a refusal | `LockHasReason` |
| Start in the project's folder while the branches are not read | `StartsInUsualPlace` |
| Follow the usual place after a message was sent | `ChatIsWhereShown` or `OnePlaceAsked` |
