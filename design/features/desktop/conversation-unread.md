# Unreadable conversation transcript note and Agents overview peek

## User intent

When the gateway lists a running conversation but refuses `conversation.subscribe`
as `temporarily_unavailable`, both the open transcript note (inside the chat area)
and the Agents overview peek (beside the list at 1440px and beneath the row at
700px) display the conversation-read failure copy and never the unconfirmed-call
copy.

Sources, each quoted where a rule below rests on it:

- [Read a conversation and watch the response](../../../docs/state/services/desktop/chat/read-a-conversation-and-watch-the-response.md):
  unreadable conversation status copy in the transcript.
- [Review agents, answer requests, and reply from the overview](../../../docs/state/services/desktop/workspace/review-agents-answer-requests-and-reply-from-the-overview.md):
  unreadable conversation status copy in the Agents peek beside and beneath.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/conversation-unread.mjs`).

## Observations and assumptions

- The window loads `/desktop.html` over a scripted Playwright WebSocket gateway
  that lists one running conversation and refuses `conversation.subscribe`.

## Requirements

- **UNREAD-001**: When `conversation.subscribe` fails with `temporarily_unavailable`, the transcript note and both wide and narrow Agents overview peeks display `"Nessa couldn’t read this conversation just now."` inside their regions without calling unexpected gateway methods.
  Required scenarios: unreadable-conversation-transcript-note-and-overview-peek

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/conversation-unread.ts` on
  a local world with Chromium. It replaces
  `verification/desktop/scripts/conversation-unread.mjs`.

## Verification

- `verification/eval/desktop/stories/conversation-unread.ts`
