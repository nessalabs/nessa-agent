# Pasting screenshots into the composer

## User intent

A person pastes a screenshot image into the composer textarea: it appears as a
thumbnail tile without typing text into the field, clears from the composer
upon sending, is stored intact on the conversation turn and forwarded to the
agent with its exact MIME type and byte length, and renders back on the user's
sent message bubble from the conversation record rather than the temporary
local preview.

Sources, each quoted where a rule below rests on it:

- [Compose and send the first message](../../../docs/state/services/desktop/chat/compose-and-send-the-first-message.md):
  pasted image attachments stage as composer tiles, clear on send, and persist
  as conversation attachments rendered on the sent user message.
- Tracking issue `#1974` (`#2045`, replacing the `paste` stress step).

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner,
  with a mock Codex agent that reports `${prompt.images}` back in its reply.

## Requirements

- **PASTE-001**: Pasting a PNG screenshot into the composer stages one image tile without inserting text, clears the tile on Send, persists the exact MIME type and byte size on the gateway turn and delivers it to the agent, and renders the held attachment on the sent user bubble.
  Required scenarios: pasted-screenshot-sent-and-rendered

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/composer-paste.ts` on a
  local world with the Chromium window and mock Codex. It replaces the stress
  step `paste`.

## Verification

- `verification/eval/desktop/stories/composer-paste.ts`
