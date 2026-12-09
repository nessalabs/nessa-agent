# Desktop responsive layout across widths

## User intent

Resizing the desktop window across narrow and wide viewports preserves a new
session home's draft across shape transitions, prevents composer controls from
overlapping across split panes, folds and unfolds the Settings sidebar at narrow
and wide widths, and keeps the Agents overview header above its scroll region
with Escape clearing active count filters before leaving the overview.

Sources, each quoted where a rule below rests on it:

- [Personalize the home, header, and composer](../../../docs/state/services/desktop/workspace/personalize-the-home-header-and-composer.md):
  home shape crossings preserving draft text and composer layout.
- [Fold, reveal, and resize side columns](../../../docs/state/services/desktop/workspace/fold-reveal-and-resize-side-columns.md):
  responsive sidebar folding in Settings and workspace.
- [Review agents, answer requests, and reply from the overview](../../../docs/state/services/desktop/workspace/review-agents-answer-requests-and-reply-from-the-overview.md):
  overview header layout and two-step Escape filter clearing.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/responsive.mjs`).

## Observations and assumptions

- Runs in the Chromium desktop-host window against a local gateway and mock
  Codex across narrow and wide viewports.

## Requirements

- **RESP-001**: New-session home drafts survive shape crossings, composer controls never overlap across widths, Settings folds and unfolds its sidebar by width, and the Agents overview header stays above its list with Escape clearing count filters before exiting.
  Required scenarios: desktop-responsive-composer-chips-settings-fold-home-shape-and-overview-header

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/window-responsive.ts` on a
  local world with the Chromium desktop-host window and mock Codex. It replaces
  `verification/desktop/scripts/responsive.mjs`.

## Verification

- `verification/eval/desktop/stories/window-responsive.ts`
