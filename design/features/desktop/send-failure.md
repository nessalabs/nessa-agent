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
- **SENDFAIL-003**: A message past the bound the gateway puts on its text, counted with the quotes it carries, is never taken from where it was written: Send is held and says the message is too long, Return leaves the draft as it is, no failed message appears, and the draft sends once it is short enough. This holds in an open chat, a new chat's first message, a chat shared with the person and the Agents overview's reply, also while the agent works, when Stop, in Send's place, says it. A new chat started from words given elsewhere keeps words that are too long in its composer.
  Required scenarios: too-long-kept

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/send-failure.ts` on a
  local world with Chromium and mock Codex. It replaces
  `verification/desktop/scripts/send-failure.mjs`.
- [x] `unit` `src/desktop/workspace/adapters/store/session-commands.test.ts`: the
  bound at its last byte, in an open and a new chat, and that nothing too long
  is left to be sent again. The bound is the protocol's
  (`MAX_MESSAGE_TEXT_BYTES`, generated); the numbers the pure models keep are
  held to it here and in `src/conversation/adapters/gateway/effects.test.ts`.
- [x] `unit` `src/desktop/workspace/ui/panes/pane-refused-first-message.test.tsx`
  and `src/desktop/workspace/ui/overview/reply-pill.test.tsx`: what Send says,
  and that Return leaves the draft.
- [x] `unit` `src/desktop/ui/composer.test.tsx`: Stop says it while the agent
  works.

## Verification

- `verification/eval/desktop/stories/send-failure.ts`
- SENDFAIL-002: `verification/eval/desktop/stories/send-failure-card-wrap.ts`
  refuses a reply from the overview's peek in Chromium and WebKit and measures
  the card wide and at 240 px.
