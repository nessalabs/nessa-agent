# A new chat's home after its first message is refused

## User intent

A person starts a new chat from its home and sends the first message. When
the gateway refuses that message, the chat shows it under a "Send again ·
Dismiss" row. Pressing Dismiss lets the message go: the chat was never
started, so the pane turns back into the new chat's home. The pane shows
that home alone. Nothing of the chat that never began stays below it, not
its message, not its title and not a second composer.

Sources, each quoted where a rule below rests on it:

- `unsentDiscarded` in `src/desktop/workspace/application/usecases/sessions.ts`:
  "A session the source never began, left with nothing to begin it, was
  never a session: its pane goes back to a new session's home under the same
  id [...] and it leaves the lists."
- `Pane` in `src/desktop/workspace/ui/panes/pane.tsx`: "One pane: its
  header, and a new session's home or a conversation."

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the
  owner. A new window opens on a new chat's home.
- The gateway's refusal of the first message is played at the window's
  socket: the story answers the window's `conversation.create` with
  `model_account_missing`, the refusal a team chat with no model key gets.
  Everything else on that socket goes to the real gateway.
- Which record of an id a pane shows is decided once, by the newest record
  the window held of it (`src/desktop/workspace/model/last-record.ts`), and
  every walk of draft and session records up to four steps is checked in
  `last-record.test.ts`.

## Requirements

- **NEWCHAT-001**: A new chat's first message that the gateway refused, once Dismissed, leaves the pane showing only the new chat's home with its one composer, and no part of the chat that never began.
  Required scenarios: refused-first-message-dismissed

## Plan

- [x] `unit` `src/desktop/workspace/model/last-record.test.ts`: exhaustive
  walks of draft and session records; the pane never shows both.
- [x] `unit` `src/desktop/workspace/ui/panes/pane-refused-first-message.test.tsx`:
  the pane after Dismiss holds the home and no conversation.
- [x] `eval` Story `verification/eval/desktop/stories/new-chat-refused-dismissed.ts`
  on a local world with a mock Codex and the Chromium window.

## Verification

- `src/desktop/workspace/model/last-record.test.ts`
- `src/desktop/workspace/ui/panes/pane-refused-first-message.test.tsx`
- `verification/eval/desktop/stories/new-chat-refused-dismissed.ts`
