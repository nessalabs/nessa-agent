# Committed transcript order and reload persistence

## User intent

Committed user and agent turns render in order without unconfirmed or omitted
history notices on complete conversations, and persist cleanly across a full
window reload.

Sources, each quoted where a rule below rests on it:

- [Read a conversation and watch the response](../../../docs/state/services/desktop/chat/read-a-conversation-and-watch-the-response.md):
  committed turn ordering and transcript hydration.
- [Transcript turn text](../../../docs/state/services/desktop/workspace/transcript-turn-text.md):
  committed message presentation without unconfirmed history notices.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/committed-transcript.mjs`).

## Observations and assumptions

- Runs in the Chromium desktop-host window against a local gateway and mock
  Codex.

## Requirements

- **COMMITTR-001**: Committed user and agent turns render in order with zero unconfirmed/omitted history notices and persist across window reload.
  Required scenarios: committed-transcript-turns-order-and-reload-persistence

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/committed-transcript.ts`
  on a local world with the Chromium desktop-host window and mock Codex. It
  replaces `verification/desktop/scripts/committed-transcript.mjs`.

## Verification

- `verification/eval/desktop/stories/committed-transcript.ts`
