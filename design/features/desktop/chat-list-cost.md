# Chat list WebSocket frame ledger and bounded open traffic

## User intent

Switching between seeded conversations in the desktop window opens each
conversation's transcript without repeatedly re-fetching the entire
`conversation.list` catalogue on every click.

Sources, each quoted where a rule below rests on it:

- [Load, browse, and resynchronize the workspace](../../../docs/state/services/desktop/workspace/load-browse-and-resynchronize-the-workspace.md):
  live list subscription without redundant one-shot list reloads on chat switch.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/chat-list-cost.mjs`).

## Observations and assumptions

- Observes outgoing WebSocket frames on a fresh Chromium desktop-host window
  while switching across 6 of 10 seeded conversations.

## Requirements

- **LISTCOST-001**: Switching across multiple conversations in the desktop window triggers at most bounded `conversation.list` traffic and zero page errors.
  Required scenarios: chat-list-websocket-frame-ledger-and-bounded-open-traffic

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/chat-list-cost.ts` on a
  local world with the Chromium desktop-host window and mock Codex. It replaces
  `verification/desktop/scripts/chat-list-cost.mjs`.

## Verification

- `verification/eval/desktop/stories/chat-list-cost.ts`
