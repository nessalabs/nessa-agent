# User attachments survive reload and fit across widths

## User intent

Files and images attached to a user turn render as an accessible attachment list
in the transcript, survive a full page reload, and fit cleanly without
horizontal overflow across narrow and wide viewports.

Sources, each quoted where a rule below rests on it:

- [Compose and send the first message](../../../docs/state/services/desktop/chat/compose-and-send-the-first-message.md):
  staging, sending, and displaying user-attached images and files.
- [Read a conversation and watch the response](../../../docs/state/services/desktop/chat/read-a-conversation-and-watch-the-response.md):
  persisted attachment metadata rendered after reload.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/user-attachments.mjs`).

## Observations and assumptions

- Runs in Chromium against a local gateway and mock Codex, attaching a text
  file and PNG via Playwright's `filechooser` event.

## Requirements

- **USERATT-001**: Attached text and image inputs render with an accessible attachment list label, persist across reload, and fit without overflow at 600px and 1280px.
  Required scenarios: user-attachments-survive-reload-and-fit-across-widths

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/user-attachments.ts` on a
  local world with Chromium and mock Codex. It replaces
  `verification/desktop/scripts/user-attachments.mjs`.

## Verification

- `verification/eval/desktop/stories/user-attachments.ts`
