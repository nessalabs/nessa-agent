# Menu-bar panel tabs, sent bubbles, composer controls, details, and archive undo

## User intent

The menu-bar panel renders tabs as page dots with the selected tab expanded into
a bar, styles sent bubbles with the chat accent and rim, reveals the model name
only after a resting hover, grows and shrinks the `+` composer tray from `+`
(with no Agent downloads), opens Conversation details without an Approvals group,
ignores sideways wheel swipes on Messages rows, and archives via `Shift+F10` with
an Undo card that restores the conversation.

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

- **MENUPNL-001**: The menu-bar panel draws page-dot tabs with an expanded active bar, accent-styled sent bubbles, hover-delayed model hint, animated `+` tray with no Agent downloads, Approvals-free Details sheet, inert Messages row swipes, and `Shift+F10` Archive with Undo restoration.
  Required scenarios: menu-panel-dots-bubble-controls-details-and-archive-undo

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/menu-panel.ts` on a local
  world with the Chromium desktop-host window and mock Codex. It replaces the
  stress step `menuPanel`.

## Verification

- `verification/eval/desktop/stories/menu-panel.ts`
