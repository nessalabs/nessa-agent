---
id: desktop-chat-change-access-in-the-panel
title: Change tool approval in the panel
kind: statechart
status: implemented
summary: Tool approval can be changed at any time, also while the agent works. A
  change the gateway refuses because of that work is kept and asked for once
  more when the chat is at rest.
parent: desktop-chat
sources:
  - src/conversation/model/held-access.ts
  - src/conversation/application/queries/access-pick.ts
  - src/conversation/application/queries/keeps-working.ts
  - src/conversation/application/usecases/apply-view.ts
  - src/conversation/adapters/store/slice.ts
  - src/conversation/ui/use-conversation.ts
  - src/panel/ui/composer-tray.tsx
  - src/panel/ui/app.tsx
diagramLinks: {}
sourceRevision: "6738ae4aebb37b7bc8da31ff989d3d88dc21aab6"
---
# Change tool approval in the panel

The + menu's Tool approval row takes Ask, Auto or Full while the agent works,
while it waits for an answer and while messages wait. The gateway takes a change
during a turn at once, and a raise to Full allows the question that waits. It
refuses one while a message waits that has not started, so the panel keeps that
pick, shows it as picked without a notice, and asks again when nothing is left to do.

## Who owns what

| Fact | Owner | How others learn it |
| --- | --- | --- |
| The mode a chat runs at, and a change on its way | the gateway | `approvalMode` and `approvalModeChange` in the view the panel follows |
| The pick that waits, and the mode it was picked over | `accessHeld` on the chat in the panel's store | `shownAccess` says what the row shows |
| What a refusal does to a pick | `refusedPick` in `held-access.ts` | `controlConversation` asks it after it has read the chat again |
| Whether the row takes a pick | `takesAccessPick` in `access-pick.ts` | the row, and every pick |
| Whether the chat is at rest | `keepsWorking` | a kept pick waits for it |
| That an answer or a change is on its way | `control-turns.ts`, shown as `controlPending` | one change at a time; a send waits for its end |

```mermaid
stateDiagram-v2
    [*] --> Settled
    Settled --> Asking: pick another mode
    Asking --> Settled: taken, also during a turn
    Asking --> Kept: refused, with work in the way
    Asking --> Said: refused, with nothing in the way
    Asking --> Settled: refused, but the chat runs at it already
    Kept --> Kept: view, chat still at work
    Kept --> Asking: chat at rest, or another mode picked
    Kept --> Settled: the mode it runs at is picked / nothing is sent
    Kept --> Settled: changed in another window / pick dropped
    Said --> Asking: pick another mode
```

| While this is out | What can change | What happens |
| --- | --- | --- |
| The gateway's answer | the turn ends | the chat is read again before the refusal is judged; a pick made during work is asked for once more at rest |
| The gateway's answer | another window changes the mode | the pick is not kept over it |
| The gateway's answer | the connection is lost | that is said, and the pick is dropped, since its outcome is unknown |
| The gateway's answer | the change is taken, but the waiting question can't be allowed | that is said, and the row shows the new mode |
| A kept pick | another window changes the mode and back before the panel reads the chat | the panel cannot tell, and the pick stays |
| A kept pick | the chat closes, or the panel starts again | the pick is gone; the row shows what the gateway says |
| A kept pick | the connection is lost | it waits until the chat has been read again |
| The Turn on question for Full | another change starts | Turn on rests until that is over |

An agent's own request for more access does not keep a pick: its question says
what became of it ([ACCESS-004](../../../../../design/features/agents/access-modes.md)).
The desktop window keeps its picks by the same rule in its own store
(`src/desktop/workspace/application/usecases/access.ts`).

## Rules

Every order of picks, work, late views, answers and other windows' changes is
explored on the real functions in `access-pick.test.ts`, with two broken rules
it must catch:

- A kept pick was made over the mode the chat is seen to run at.
- Every pick ends: taken, said, or given up for another change.
- Nothing kept is asked for while the chat is seen at work.

The store's side is tested in `pick-access.test.ts`, and the whole in the running
panel by `panel-picks-access-during-a-turn`.
