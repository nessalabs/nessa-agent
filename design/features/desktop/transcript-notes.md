# Transcript long unbroken text wraps within column without overflow

## User intent

Transcript rows containing very long unbroken tokens wrap cleanly inside their
column bounds, leaving neither the transcript column nor the page scrolling
horizontally.

Sources, each quoted where a rule below rests on it:

- [Transcript turn text](../../../docs/state/services/desktop/workspace/transcript-turn-text.md):
  text wrapping and column containment for transcript messages and notes.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/transcript-notes.mjs`).

## Observations and assumptions

- Runs in the Chromium desktop-host window against a local gateway and mock
  Codex at 900px width.

## Requirements

- **TRNOTES-001**: Long unbroken words in transcript messages wrap inside their message row and transcript column without horizontal overflow.
  Required scenarios: transcript-long-unbroken-text-wraps-within-column-without-overflow

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/transcript-notes.ts` on a
  local world with the Chromium desktop-host window and mock Codex. It replaces
  `verification/desktop/scripts/transcript-notes.mjs`.

## Verification

- `verification/eval/desktop/stories/transcript-notes.ts`
