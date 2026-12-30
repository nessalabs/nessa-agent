# Ambient light texture and 79-row Agents overview Show All

## User intent

The desktop workspace's drifting ambient light uses two scaled 192px textures
with no live CSS blur filter, and opening the Agents overview over 79 seeded
conversations completes its initial list and Show All within 10 seconds, with all
79 chats reached by scrolling.

Sources, each quoted where a rule below rests on it:

- [Review agents, answer requests, and reply from the overview](../../../docs/state/services/desktop/workspace/review-agents-answer-requests-and-reply-from-the-overview.md):
  Agents overview listing and Show All behavior over many sessions.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/ambient-overview.mjs`).

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner,
  with 79 seeded conversations and mock Codex.

## Requirements

- **AMBIENT-001**: The workspace renders two 192px scaled ambient lights with `filter: none`, and opening Agents overview with 79 conversations finishes initial listing and Show All within 10 seconds. Only the rows near the screen are drawn, and scrolling to the end passes all 79 chats, each once.
  Required scenarios: ambient-light-texture-and-79-row-overview-show-all

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/ambient-overview.ts` on a
  local world with the Chromium window and mock Codex. It replaces
  `verification/desktop/scripts/ambient-overview.mjs`.

## Verification

- `verification/eval/desktop/stories/ambient-overview.ts`
