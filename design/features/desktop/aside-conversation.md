# Switch to and talk in a second conversation

## User intent

A person opens a second conversation from the sidebar while another
conversation is active, sends a follow-up message in that second conversation,
sees the reply rendered in the window and stored by the gateway, and switches
back to the original conversation without losing either transcript.

Sources, each quoted where a rule below rests on it:

- [Send and manage follow-ups](../../../docs/state/services/desktop/chat/send-and-manage-follow-ups.md):
  follow-up messages submitted in the active conversation append to that
  conversation's transcript without disturbing other chats.
- Tracking issue `#1974` (`#2045`, replacing the `aside` stress step).

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner,
  with a mock Codex agent answering turns in both conversations.

## Requirements

- **ASIDE-001**: Opening a second conversation from the sidebar, sending a follow-up message in it, and switching back to the original conversation renders each conversation's own replies and stores the follow-up on the gateway.
  Required scenarios: switch-and-talk-in-second-chat

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/aside-conversation.ts` on a
  local world with the Chromium window and mock Codex. It replaces the stress
  step `aside`.

## Verification

- `verification/eval/desktop/stories/aside-conversation.ts`
