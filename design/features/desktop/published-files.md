# Published file card column layout and exact download save

## User intent

A file published by an agent through `publish_file` renders its card inside the
transcript column without horizontal overflow, and clicking Save downloads the
exact published bytes under the published filename without leaving a temporary
`a[download]` element in the DOM.

Sources, each quoted where a rule below rests on it:

- [Read a conversation and watch the response](../../../docs/state/services/desktop/chat/read-a-conversation-and-watch-the-response.md):
  published file cards rendered inline in the transcript.
- [Chat details card and focus view](../../../docs/state/services/desktop/workspace/chat-details-card-and-focus-view.md):
  saving published outputs cleanly.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/published-files.mjs`).

## Observations and assumptions

- Runs in Chromium against a local gateway and mock Codex calling
  `nessa-agents` `publish_file`.

## Requirements

- **PUBFILES-001**: A published file card stays inside the transcript column and its Save button downloads the exact published bytes under the published filename with no residual `a[download]` element.
  Required scenarios: published-file-card-column-layout-and-exact-download-save
- **PUBFILES-002**: Several non-picture files published in one turn show as one group that keeps the same width open and closed: closed, its rows take no height and are inert; open, every row sits inside the card and each Save downloads that file's exact bytes, in Chromium and WebKit.
  Required scenarios: several-published-files-fold-into-a-group-that-opens-to-each-save

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/published-files.ts` on a
  local world with Chromium and mock Codex. It replaces
  `verification/desktop/scripts/published-files.mjs`.

- [x] `eval` Story `verification/eval/desktop/stories/published-file-group.ts`
  for PUBFILES-002, in Chromium and WebKit.

## Verification

- `verification/eval/desktop/stories/published-files.ts`
- `verification/eval/desktop/stories/published-file-group.ts`
