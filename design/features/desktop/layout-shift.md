# Desktop cold load cumulative layout shift within budget

## User intent

Loading the desktop window cold across phone (390x844), desktop (1100x760), and
wide (1440x900) viewports mounts the workspace and lists gateway conversations
with cumulative layout shift (CLS) at or below 0.1 and zero page errors.

Sources, each quoted where a rule below rests on it:

- [Show the chat list from its first frame](../../../docs/state/services/desktop/workspace/show-the-chat-list-from-its-first-frame.md):
  stable first-frame layout without unexpected shifts.
- [Open, dismiss, and reopen the desktop window](../../../docs/state/services/desktop/workspace/open-dismiss-and-reopen-the-desktop-window.md):
  clean window mount across supported sizes.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/layout-shift.mjs`).

## Observations and assumptions

- Measures Layout Instability API entries via `PerformanceObserver` across
  fresh Chromium contexts at 390x844, 1100x760, and 1440x900.

## Requirements

- **CLS-001**: Cold-loading `/desktop.html` at phone, desktop, and wide viewports stays at or below 0.1 cumulative layout shift with zero page errors.
  Required scenarios: desktop-cold-load-cumulative-layout-shift-within-budget

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/layout-shift.ts` on a
  local world with the Chromium desktop-host window and mock Codex. It replaces
  `verification/desktop/scripts/layout-shift.mjs`.

## Verification

- `verification/eval/desktop/stories/layout-shift.ts`
