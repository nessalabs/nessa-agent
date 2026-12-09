# Desktop interactive turn and list switch responsiveness

## User intent

With multiple conversations seeded on the local gateway, switching rapidly
between conversations in the desktop window and submitting a live interactive
turn completes cleanly and displays the agent's reply with zero page errors.

Sources, each quoted where a rule below rests on it:

- [Load, browse, and resynchronize the workspace](../../../docs/state/services/desktop/workspace/load-browse-and-resynchronize-the-workspace.md):
  responsive conversation switching across a populated list.
- [Start a workspace session, send, and retry](../../../docs/state/services/desktop/workspace/start-a-workspace-session-send-and-retry.md):
  sending an interactive turn and displaying the reply.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/alpha-perf.mjs`).

## Observations and assumptions

- Seeds 8 conversations concurrently against `mock.codex()`'s default scenario,
  switches across 4 conversations, and sends a live interactive turn.

## Requirements

- **ALPHAPERF-001**: Switching across seeded conversations and sending an interactive turn in the desktop window completes cleanly with zero page errors.
  Required scenarios: desktop-window-interactive-turn-and-list-switch-without-stalls

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/alpha-perf.ts` on a
  local world with the Chromium desktop-host window and mock Codex. It replaces
  `verification/desktop/scripts/alpha-perf.mjs`.

## Verification

- `verification/eval/desktop/stories/alpha-perf.ts`
