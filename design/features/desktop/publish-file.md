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
- Tracking issue `#2181`, Saurav: "the agent should always show things like an
  artifact instead of mentioning it by name or path it wrote things to".
  PUBLISH-002 rests on it.
- Saurav, 2026-12-13, testing the dev build: an agent published `lupin.md`
  as "Lupin Plant Overview" and the doc opened with nothing in it.
  PUBLISH-003 rests on it.
- Saurav, 2026-12-13, after "Sherlock Holmes Research Brief" showed as a plain
  file: "can we make the publish function take care fo that itself?".
  PUBLISH-003 rests on it.

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner,
  with a mock Codex agent invoking `nessa-agents` `publish_file`.

## Requirements

- **PUBLISH-001**: Publishing the same file path twice keeps one artifact with the second digest while refusing outside-folder paths with `outside_folder`, renders one card in the chat, and deleting it from Outputs with confirmation removes it from Outputs, gateway artifacts, and the chat.
  Required scenarios: publish-replace-refuse-outside-and-delete-output
- **PUBLISH-002**: Every agent is told, in Nessa's own instructions at launch, to show a file it makes for the person with `publish_file` and to name it in its reply, never by its path, so the file reaches the chat as a card. Which files to publish is said once, in `publish_file`'s description.
  Required scenarios: agent-told-to-publish
- **PUBLISH-003**: `publish_file` alone decides a published file's media type, from the published file's own extension: the agent cannot declare one (a `mediaType` argument is refused) and the title never decides, so a markdown file published under a title such as "Lupin Plant Overview" opens as a document showing its text, in Chromium and WebKit, and a file with no known extension is a download.
  Required scenarios: titled-markdown-opens-as-document

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/publish-file.ts` on a local
  world with the Chromium window and mock Codex. It replaces the stress step
  `publish`.
- [x] `eval` Story
  `verification/eval/desktop/stories/publish-file-agent-told-to-publish.ts` on a
  local world with mock Claude, which echoes the system prompt it was given.
- [x] `unit` `spec_publish_002_agent_told_to_publish` in
  `crates/nessa-server/tests/conversation/launch_configuration.rs`.
- [x] `unit` `spec_publish_003_only_the_published_file_names_its_type` in
  `crates/nessa-conversation/src/application/publish_file.rs`.
- [x] `eval` Story
  `verification/eval/desktop/stories/publish-file-titled-document.ts` on a
  local world with Chromium and WebKit windows and mock Codex.

## Verification

- `verification/eval/desktop/stories/publish-file.ts`
- `verification/eval/desktop/stories/publish-file-agent-told-to-publish.ts`
- `crates/nessa-server/tests/conversation/launch_configuration.rs`
- `crates/nessa-conversation/src/application/publish_file.rs`
- `verification/eval/desktop/stories/publish-file-titled-document.ts`
