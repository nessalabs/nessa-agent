# Tool disclosure header stability and transcript follow

## User intent

Expanding or collapsing a tool trace header, individual tool call row, or folded
earlier-calls row keeps the clicked header stable within 1px (no upward scroll
jump) while temporarily disabling `overflow-anchor`, draws the waterfall mini-bar,
duration bars, and time axis, and allows subsequent transcript growth at the end
to continue following within 24px.

Sources, each quoted where a rule below rests on it:

- [Transcript follow](../../../docs/state/services/desktop/workspace/transcript-follow.md):
  holding scroll position during tool disclosure and resuming follow at the end.
- [Read a conversation and watch the response](../../../docs/state/services/desktop/chat/read-a-conversation-and-watch-the-response.md):
  tool trace waterfall header, step expansion, and folded earlier calls.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/tool-disclosure.mjs`).

## Observations and assumptions

- The window is the gateway's web window in Chromium at 1280x720 with mock Codex
  executing a six-tool turn separated by pauses.

## Requirements

- **TOOLDISC-001**: Expanding/collapsing the tool trace header (at end and at top), opening a tool call row, and expanding folded earlier calls each keep the clicked header within 1px with `overflow-anchor: none`, and subsequent growth at the end stays pinned within 24px.
  Required scenarios: tool-disclosure-header-stability-and-follow

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/tool-disclosure.ts` on a
  local world with the Chromium window and mock Codex. It replaces
  `verification/desktop/scripts/tool-disclosure.mjs`.

## Verification

- `verification/eval/desktop/stories/tool-disclosure.ts`
