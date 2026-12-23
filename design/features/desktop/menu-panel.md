# Menu-bar panel tabs, sent bubbles, composer controls, details, and archive undo

## User intent

The menu-bar panel renders tabs as page dots with the selected tab expanded into
a bar, styles sent bubbles with the chat accent and rim, reveals the model name
only after a resting hover, grows and shrinks the `+` composer tray from `+`
(with no Agent downloads), offers Open Nessa app in that tray, draws no focus
ring or sideways scroll on a tray opened with the pointer while keeping
keyboard focus visible, opens Conversation details without an Approvals group,
ignores sideways wheel swipes on Messages rows, and archives via `Shift+F10` with
an Undo card that restores the conversation. A chat in it takes the same commands
as in the desktop window: allow or deny a tool, answer a question, stop a turn.

Sources, each quoted where a rule below rests on it:

- [Switch the floating panel's surface](../../../docs/state/services/desktop/workspace/switch-the-floating-panel-s-surface.md):
  panel page dots, Messages switching, composer tray, and Details sheet.
- [Find, archive, or delete a conversation](../../../docs/state/services/desktop/chat/find-archive-or-delete-a-conversation.md):
  archiving from Messages via keyboard menu and restoring via Undo card.
- Tracking issue `#1974` (`#2045`, replacing the `menuPanel` stress step).

## Observations and assumptions

- The panel runs at 420x760 on `/index.html` with `gatewayHost({ panel: true })`
  against a local gateway and mock Codex.

## Requirements

- **MENUPNL-001**: The menu-bar panel draws page-dot tabs with an expanded active bar, accent-styled sent bubbles, hover-delayed model hint, animated `+` tray with no Agent downloads and an Open Nessa app row that asks the host to open the main app, no focus ring and no sideways scroll on a tray opened by pointer while keyboard focus stays visible, Approvals-free Details sheet, inert Messages row swipes, and `Shift+F10` Archive with Undo restoration.
  Required scenarios: menu-panel-dots-bubble-controls-details-and-archive-undo, menu-panel-tray-pointer-focus-webkit
- **MENUPNL-002**: From the menu-bar panel a person allows a tool the agent asks for, however long what it runs is, answers the agent's question, and stops a running turn. The gateway and the agent act on each as chosen, and the chat takes the next message.
  Required scenarios: panel-allows-a-tool-answers-a-question-and-stops-a-turn

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/menu-panel.ts` on a local
  world with the Chromium desktop-host window and mock Codex. It replaces the
  stress step `menuPanel`.
- [x] `commands` Story `verification/eval/desktop/stories/panel-chat-commands.ts`,
  with mock Claude, which can ask a question of its own.

## Verification

- `verification/eval/desktop/stories/menu-panel.ts`
- `verification/eval/desktop/stories/menu-panel-tray-focus-webkit.ts`: the
  pointer and keyboard focus of the `+` tray in WebKit, where a row focused by
  script after a pointer open matches `:focus-visible` and drew the ring.
- `verification/eval/desktop/stories/panel-chat-commands.ts`
