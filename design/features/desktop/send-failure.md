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
- **SENDFAIL-002**: The send failure card above the Agents overview's reply pill keeps one button, Send again, beside its text while both fit, and moves it under the text at the text's full width when they do not, inside the card. Copy rests by the heading as a small faint icon when the host offers a clipboard, the same control failure screens use, and Discard is an icon-only ✕ after Send again.
  Required scenarios: overview-card-actions-wrap-full-width

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/send-failure.ts` on a
  local world with Chromium and mock Codex. It replaces
  `verification/desktop/scripts/send-failure.mjs`.

## Verification

- `verification/eval/desktop/stories/send-failure.ts`
- SENDFAIL-002: `verification/eval/desktop/stories/send-failure-card-wrap.ts`
  refuses a reply from the overview's peek in Chromium and WebKit and measures
  the card wide and at 240 px.
