---
id: "desktop-chat"
title: "Chat"
kind: "feature"
status: "mixed"
summary: "The floating panel lets you send messages, follow work and reopen conversations through the real gateway."
parent: "desktop"
sources:
  - "src/conversation/adapters/scenario/effects.ts"
  - "docs/guides/gateway-chat.md"
  - "crates/nessa-sdk/docs/agent_execution/README.md"
  - "docs/ARCHITECTURE.md"
diagramLinks:
  F0: "desktop-chat-compose-and-send-the-first-message"
  F1: "desktop-chat-read-a-conversation-and-watch-the-response"
  F2: "desktop-chat-recover-a-refused-or-unconfirmed-send"
  F3: "desktop-chat-send-and-manage-follow-ups"
  F4: "desktop-chat-stop-active-and-queued-work"
  F5: "desktop-chat-close-switch-reopen-and-restore-tabs"
  F6: "desktop-chat-rename-a-tab-and-inspect-conversation-details"
  F7: "desktop-chat-find-archive-or-delete-a-conversation"
  F8: "desktop-chat-dictate-into-the-composer"
  F9: "desktop-chat-answer-a-permission-question-in-the-panel"
  F10: "desktop-chat-edit-a-message-in-its-card"
  F11: "desktop-chat-answer-an-agents-question-in-the-panel"
  F12: "desktop-chat-pull-checks-card"
  F13: "desktop-chat-moving-picture"
  F14: "desktop-chat-change-access-in-the-panel"
  F15: "desktop-chat-change-the-model-in-the-panel"
---

# Chat

The floating panel lets you send messages, follow work and reopen conversations through the real gateway. Each flow below follows one user action.

Acceptance is different from agent completion. Closing a tab is different from Stop or Delete. The desktop workspace has separate [connection modes](../workspace/README.md#connection-modes). Its sample controls do not prove gateway execution.

## Feature overview

These boxes open related pages. They are parts of the system, rather than mutually exclusive runtime states.

```mermaid
flowchart TB
    Feature["Browse this feature"]
    F0["Compose and send the first message"]
    Feature --> F0
    F1["Read a conversation and watch the response"]
    Feature --> F1
    F2["Recover a refused or unconfirmed send"]
    Feature --> F2
    F3["Send and manage follow-ups"]
    Feature --> F3
    F4["Stop active and queued work"]
    Feature --> F4
    F5["Close, switch, reopen, and restore tabs"]
    Feature --> F5
    F6["Rename a tab and inspect conversation details"]
    Feature --> F6
    F7["Find, archive, or delete a conversation"]
    Feature --> F7
    F8["Dictate into the desktop composer"]
    Feature --> F8
    F9["Answer a permission question in the panel"]
    Feature --> F9
    F10["Edit a message in its card"]
    Feature --> F10
    F11["Answer an agent's question in the panel"]
    Feature --> F11
    F12["Watch a pull request's checks in its card"]
    Feature --> F12
    F13["Draw the moving picture behind a card"]
    Feature --> F13
    F14["Change tool approval in the panel"]
    Feature --> F14
    F15["Change the model in the panel"]
    Feature --> F15
```

## Browse flows

- [Answer a permission question in the panel](answer-a-permission-question-in-the-panel.md)
- [Answer an agent's question in the panel](answer-an-agents-question-in-the-panel.md)
- [Change the model in the panel](change-the-model-in-the-panel.md)
- [Change tool approval in the panel](change-access-in-the-panel.md)
- [Close, switch, reopen, and restore tabs](close-switch-reopen-and-restore-tabs.md)
- [Compose and send the first message](compose-and-send-the-first-message.md)
- [Dictate into the desktop composer](dictate-into-the-composer.md)
- [Draw the moving picture behind a card](draw-the-moving-picture-behind-a-card.md)
- [Edit a message in its card](edit-a-message-in-its-card.md)
- [Find, archive, or delete a conversation](find-archive-or-delete-a-conversation.md)
- [Read a conversation and watch the response](read-a-conversation-and-watch-the-response.md)
- [Recover a refused or unconfirmed send](recover-a-refused-or-unconfirmed-send.md)
- [Rename a tab and inspect conversation details](rename-a-tab-and-inspect-conversation-details.md)
- [Send and manage follow-ups](send-and-manage-follow-ups.md)
- [Stop active and queued work](stop-active-and-queued-work.md)
- [Watch a pull request's checks in its card](watch-a-pull-requests-checks-in-its-card.md)

## Model coverage

Disposition: component index. Navigation and ownership index, not an independent runtime state machine.

Excluded: Each linked feature retains its own model and source scope.

Source review scope: owner entry points and relevant regression declarations were inventoried against frozen source `77a6b620af4d94b234294f6d273fd74b3dfb44c7`. Existing source checkpoints are retained where this was a partial review. A model result establishes bounded design safety only. Browser appearance and interaction were not checked.
