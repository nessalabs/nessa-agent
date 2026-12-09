# Chat details card layout and non-overflow across widths

## User intent

Opening the conversation details card fits within the viewport without
horizontal overflow at both narrow (600px) and wide (1280px) window widths, and
closes cleanly on Escape.

Sources, each quoted where a rule below rests on it:

- [Chat details card and focus view](../../../docs/state/services/desktop/workspace/chat-details-card-and-focus-view.md):
  details card opening, placement, and Escape dismissal.
- [Rename a tab and inspect conversation details](../../../docs/state/services/desktop/chat/rename-a-tab-and-inspect-conversation-details.md):
  inspecting conversation details without clipping or overflow.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/lease-details.mjs`).

## Observations and assumptions

- Runs in the Chromium desktop-host window against a local gateway and mock
  Codex at 600px and 1280px viewports.

## Requirements

- **LEASEDET-001**: The chat details card renders within the viewport with zero horizontal overflow across widths and closes cleanly on Escape.
  Required scenarios: chat-details-card-layout-and-non-overflow-across-widths

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/lease-details.ts` on a
  local world with the Chromium desktop-host window and mock Codex. It replaces
  `verification/desktop/scripts/lease-details.mjs`.

## Verification

- `verification/eval/desktop/stories/lease-details.ts`
