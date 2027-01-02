---
id: desktop-workspace-chat-work-card
title: Add a chat's work from the window
kind: statechart
status: implemented
parent: desktop-workspace
summary: A card after the last message adds a chat's work to the project or
  takes it back. It shows only what the gateway read from Git last.
sources:
  - src/desktop/workspace/model/chat-work.ts
  - src/desktop/workspace/ui/chrome/work-source.tsx
  - src/desktop/workspace/ui/transcript/work-card.tsx
  - design/features/desktop/chat-work-card.md
sourceRevision: "b1bf5a07ef51d6c022f00f215cbb5072e2a63336"
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ChatWorkCard.tla
  config: tla/services/desktop/workspace/ChatWorkCard.cfg
modelCheck:
  sourceRevision: "b72907370d594622ae5d204f4a83a5e77f485f86"
  checker: tlc-1.7.4
  date: 2026-12-30T13:24:44.933Z
  config: tla/services/desktop/workspace/ChatWorkCard.cfg
  modelDigest: 38fa8f230533d6b3d4d381987a0ab84d26fd2f8bde788d1eb79fccdc02111676
  states: 1620
  held:
    - TypeOK
    - NeverOlder
    - SaysWhatIs
    - ShutWhileOnItsWay
  broke: []
  unchecked: []
---
# Add a chat's work from the window

A chat with a worktree of its own shows a card after its last message. The gateway owns
[what is on the target](../../gateway/chat-work.md) and reads it from Git each time. The
window keeps only the last answer and which change is on its way.

```mermaid
stateDiagram-v2
    [*] --> Unknown: the chat is shown
    Unknown --> Nothing: no worktree of its own, or nothing to add or undo
    Unknown --> NotAdded: there is work that is not in the project
    Unknown --> Added: the last thing was an add
    NotAdded --> Asked: Merge into the branch
    Added --> Asked: Undo merge
    Asked --> Unknown: any answer, or none, and it asks the gateway again
    Nothing --> Unknown: a turn ends, or the gateway or the person is back
    NotAdded --> Unknown: a turn ends, or the gateway or the person is back
    Added --> Unknown: a turn ends, or the gateway or the person is back
```

While it is `Unknown` the last answer stays on the screen, so the card does not blink.
Each question has a number, and an answer counts only when no newer question was asked.

The window never says that work was added because it asked for it. After a change it asks
where the work stands, also when the change got no answer. If the change is still on its
way then, the next question tells: when the gateway or the person is back, or when a turn
ends.

When the newest question fails, the last answer may be old. The card then says that it
couldn't check, until a question is answered.

A refusal stays under the buttons until the next change, the end of the next turn, the
next time the chat is shown, or the gateway is back.

While [the chat's agent combines](../../gateway/chat-work-combine.md) both versions, both
buttons are shut and the card asks again a second after each answer. The unit tests hold that.

## Rules

| Rule | Meaning |
| --- | --- |
| `NeverOlder` | What the card shows is never replaced by something read earlier. |
| `SaysWhatIs` | At rest, and while nobody else changed the target, the card shows what Git has, or says that it couldn't check. |
| `ShutWhileOnItsWay` | Both buttons are shut while a change is on its way. |

## Scenario

One chat, up to three questions, and changes that are answered, refused or get no
answer. Somebody else changes the target once, and until then a question can fail. The model doesn't hold the words of a
refusal, or work and undo that are both possible at once: the unit tests hold those.

## Negative controls

| Control | Breaks |
| --- | --- |
| Show an answer that a newer question has replaced | `NeverOlder` or `SaysWhatIs` |
| Do not ask again after a change | `SaysWhatIs` |
| Leave the buttons open while a change is on its way | `ShutWhileOnItsWay` |
| Say nothing when the newest question fails | `SaysWhatIs` |

Every rule is broken by its control.
