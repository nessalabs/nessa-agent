# Titlebar safe area across workspace transitions

## User intent

Across workspace transitions at 1440x900 and 1000x700 — toggling the sidebar and
session list, splitting and closing panes, opening/closing Settings (and toggling
Settings' sidebar), and opening/leaving the Agents overview — no non-exempt text,
icon, image, input, or button paints under the macOS window controls corner.

Sources, each quoted where a rule below rests on it:

- [Fold, reveal, and resize side columns](../../../docs/state/services/desktop/workspace/fold-reveal-and-resize-side-columns.md):
  titlebar safe area preserved through sidebar and session list folds.
- [Open, split, resize, and close panes](../../../docs/state/services/desktop/workspace/open-split-resize-and-close-panes.md):
  titlebar safe area preserved through pane splits, Settings, and overview.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/safe-area.mjs`).

## Observations and assumptions

- The window runs in Chromium marked as macOS (`data-platform="macos"`) with a
  positive-control probe at `(8, 8)` verified before sampling transitions.

## Requirements

- **SAFEAREA-001**: The per-frame safe-area sampler catches a positive-control probe at `(8, 8)` and records zero violations across sidebar toggle, session-list toggle, split/close, Settings, and Agents overview transitions at 1440x900 and 1000x700.
  Required scenarios: titlebar-safe-area-protected-across-transitions

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/safe-area.ts` on a local
  world with the Chromium window and mock Codex. It replaces
  `verification/desktop/scripts/safe-area.mjs`.

## Verification

- `verification/eval/desktop/stories/safe-area.ts`
