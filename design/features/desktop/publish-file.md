# Publishing files and deleting outputs

## User intent

When an agent writes a file in its workspace and publishes it twice via
`publish_file`, the gateway keeps one artifact entry under that name carrying
the second publish's digest, refuses a path outside the workspace with
`outside_folder`, and displays a single published-file card in the chat. A
person can open Outputs from the chat details card, delete that output with
confirmation, and see it disappear from Outputs, gateway artifacts, and the
chat transcript.

Sources, each quoted where a rule below rests on it:

- [Chat details card and focus view](../../../docs/state/services/desktop/workspace/chat-details-card-and-focus-view.md):
  published artifacts appear under Outputs in chat details and can be deleted
  through the Outputs focus view.
- Tracking issue `#1974` (`#2045`, replacing the `publish` stress step).

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner,
  with a mock Codex agent invoking `nessa-agents` `publish_file`.

## Requirements

- **PUBLISH-001**: Publishing the same file path twice keeps one artifact with the second digest while refusing outside-folder paths with `outside_folder`, renders one card in the chat, and deleting it from Outputs with confirmation removes it from Outputs, gateway artifacts, and the chat.
  Required scenarios: publish-replace-refuse-outside-and-delete-output

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/publish-file.ts` on a local
  world with the Chromium window and mock Codex. It replaces the stress step
  `publish`.

## Verification

- `verification/eval/desktop/stories/publish-file.ts`
