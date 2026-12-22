# Long messages somebody else wrote

## User intent

A plugin, an app or another agent can start a chat with pages of instructions
for the agent. The person opening that chat wants the conversation, so the
message shows its opening and folds the rest away, one press from being read
in full. What the person wrote themselves is never folded.

Sources, each quoted where a rule below rests on it:

- Saurav, 2026-12-22, asked to see how Experiments looks. An experiment's chat
  opened on several screens of instructions to its agent.
- The project's coordinator, 2026-12-22: "fold away the long instructions at
  the start of an experiment's chat, keeping them one click away". Saurav has
  not confirmed this. LONGMSG-001 and LONGMSG-002 rest on it.

## Observations and assumptions

- Who wrote a message is already known (`agent`, `plugin`, `app`) and said on
  the line above it. The fold is one more entry on that line, so it needs no
  new row and applies to every sender alike.
- A message is long past 600 characters or 8 lines. Its opening is its first
  paragraph, up to 280 characters, cut at a word. These are judged from the
  text, so a row's height never depends on a measurement.
- The agent always receives the whole message. Only the drawing changes.

## Requirements

- **LONGMSG-001**: A long message an agent, a plugin or an app wrote shows its opening and a Show all control on the line that names its sender; pressing it shows every word, and Show less folds it again. A short one shows whole, with no control.
  Required scenarios: plugin-message-folds
- **LONGMSG-002**: Opening the message leaves the control where it was pressed and grows downward, also while the chat is following its end.
  Required scenarios: plugin-message-folds
- **LONGMSG-003**: A message the person wrote is never folded.
  Required scenarios: plugin-message-folds

## Plan

- [x] `unit` `src/desktop/workspace/model/long-message.test.ts`: what counts as
  long, and the opening.
- [x] `unit` `src/desktop/workspace/ui/transcript/message-long.test.tsx`: the
  fold by sender.
- [x] `unit` `src/desktop/workspace/ui/transcript/tool-disclosure.test.tsx`:
  the scroll is held through the press.
- [x] `eval` Story `verification/eval/desktop/stories/plugin-message-folds.ts`
  on a local world with the Chromium window and mock Codex.

## Verification

- `src/desktop/workspace/model/long-message.test.ts`
- `src/desktop/workspace/ui/transcript/message-long.test.tsx`
- `src/desktop/workspace/ui/transcript/tool-disclosure.test.tsx`
- `verification/eval/desktop/stories/plugin-message-folds.ts`
