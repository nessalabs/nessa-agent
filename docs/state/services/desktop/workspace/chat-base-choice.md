---
id: desktop-workspace-chat-base-choice
title: Choose where a new chat works
kind: statechart
status: implemented
parent: desktop-workspace
summary: A person chooses the project's folder or a worktree before the first
  message. The choice can't change once a message may have reached the gateway.
sources:
  - src/desktop/workspace/model/chat-base.ts
  - src/desktop/workspace/application/usecases/chat-base.ts
  - src/desktop/workspace/adapters/store/session-commands.ts
  - design/features/desktop/chat-base-choice.md
sourceRevision: "c9c580832d8b6d8d75f379e455b4c48c2815f9a8"
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ChatBaseChoice.tla
  config: tla/services/desktop/workspace/ChatBaseChoice.cfg
modelCheck:
  sourceRevision: "c9c580832d8b6d8d75f379e455b4c48c2815f9a8"
  checker: tlc-1.7.4
  date: 2026-12-30T15:18:52.312Z
  config: tla/services/desktop/workspace/ChatBaseChoice.cfg
  modelDigest: 74dce94f88a60a0eca0d714f540b78c7ddc4f5fd0671520ce832e5f25c375f5a
  states: 578
  held:
    - TypeOK
    - ChatIsWhereShown
    - OnePlaceAsked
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
    [*] --> Open: a new chat, in the project's folder
    Open --> Open: choose another place
    Open --> Asked: a message is sent with the place
    Asked --> Made: the gateway made the chat
    Asked --> Open: the gateway refused the place, and no other message is on its way
    Asked --> Unsure: no answer, or the app stopped
    Unsure --> Unsure: sent again with the same place
    Unsure --> Made: the gateway made the chat, or already had
    Made --> [*]
```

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
| `LockHasReason` | The choice is closed only while a message is on its way, or after one that got no answer. |

## Scenario

One new chat and up to three sends. A send can be made, refused or lost, its answer can
be lost, and it can arrive after the window gave up on it or the app started again. The
model doesn't hold which branch is chosen or that a choice belongs to one project: the
unit tests hold those.

## Negative controls

| Control | Breaks |
| --- | --- |
| Choose again while a message is on its way | `ChatIsWhereShown` or `OnePlaceAsked` |
| Treat no answer as a refusal | `ChatIsWhereShown` or `OnePlaceAsked` |
| Let a refusal answer for an earlier message | `ChatIsWhereShown` or `OnePlaceAsked` |
| Open again while another message is on its way | `ChatIsWhereShown` or `OnePlaceAsked` |
| Forget the choice was sent when the app restarts | `ChatIsWhereShown` or `OnePlaceAsked` |
| Stay locked after a refusal | `LockHasReason` |
