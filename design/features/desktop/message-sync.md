# Live message sync without extra subscriptions

## User intent

External turns submitted to an open conversation stream live into the desktop
transcript without opening additional `conversation.subscribe` streams during
active delivery.

Sources, each quoted where a rule below rests on it:

- [Read a conversation and watch the response](../../../docs/state/services/desktop/chat/read-a-conversation-and-watch-the-response.md):
  live streaming delivery into an open transcript.
- [Load, browse, and resynchronize the workspace](../../../docs/state/services/desktop/workspace/load-browse-and-resynchronize-the-workspace.md):
  single active subscription lifecycle without redundant re-subscribes.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/message-sync.mjs`).

## Observations and assumptions

- Observes outgoing WebSocket frames on a fresh Chromium desktop-host window
  while an external client submits three sequential turns.

## Requirements

- **MSGSYNC-001**: Live external turns render in the open desktop transcript without opening additional `conversation.subscribe` streams.
  Required scenarios: live-message-sync-without-extra-subscriptions

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/message-sync.ts` on a
  local world with the Chromium desktop-host window and mock Codex. It replaces
  `verification/desktop/scripts/message-sync.mjs`.

## Verification

- `verification/eval/desktop/stories/message-sync.ts`
