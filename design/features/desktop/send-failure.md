# Send failure compact recovery, retry without duplication, and dismiss

## User intent

When submitting a message fails, the desktop window renders a compact
`"Couldn’t send"` recovery row under the failed message (above the composer,
without raw diagnostic clutter or viewport overflow), retrying re-submits
without duplicating the user message, and clicking Dismiss removes both the
recovery row and the failed user message.

Sources, each quoted where a rule below rests on it:

- [Recover a refused or unconfirmed send](../../../docs/state/services/desktop/chat/recover-a-refused-or-unconfirmed-send.md):
  compact unsent error row, single-identity retry, and dismiss cleanup.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/send-failure.mjs`).

## Observations and assumptions

- Uses Playwright's `routeWebSocket` with `connectToServer()` to refuse
  `conversation.submit` cleanly against a local gateway and mock Codex.

## Requirements

- **SENDFAIL-001**: A refused send shows a compact recovery row without raw diagnostics or overflow, retrying does not duplicate the user message, and Dismiss removes the failed message cleanly.
  Required scenarios: send-failure-compact-recovery-retry-without-duplication-and-dismiss

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/send-failure.ts` on a
  local world with Chromium and mock Codex. It replaces
  `verification/desktop/scripts/send-failure.mjs`.

## Verification

- `verification/eval/desktop/stories/send-failure.ts`
