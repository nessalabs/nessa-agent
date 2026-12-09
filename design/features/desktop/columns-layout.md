# Desktop columns layout, no side rail, and pane clipping

## User intent

Across window sizes and sidebar or Agents overview states, the desktop window
draws no side rail, keeps every visible column left to right without overlap or
overflow past the viewport edges, covers underlying panes while the Agents
overview is open, aligns titlebar controls on the 24px traffic-lights line,
renders split panes with one non-overlapping header in the titlebar row and no
tab strip, prevents overflowing focus targets from scrolling the pane root, and
closes a split draft pane cleanly.

Sources, each quoted where a rule below rests on it:

- [Open, split, resize, and close panes](../../../docs/state/services/desktop/workspace/open-split-resize-and-close-panes.md):
  pane clipping, split headers, and closing a draft pane.
- [Fold, reveal, and resize side columns](../../../docs/state/services/desktop/workspace/fold-reveal-and-resize-side-columns.md):
  column ordering, sidebar folding, and overview cover behavior.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/columns.mjs` and `verification/desktop/scripts/lib/columns-held.test.mjs`).

## Observations and assumptions

- Runs in the Chromium desktop-host window against a local gateway and mock
  Codex across 1440x900, 1000x700, and 760x700 viewports.

## Requirements

- **COLUMNS-001**: No side rail is drawn, visible columns never overlap or leave the viewport, the Agents overview covers underlying panes, split panes draw one non-overlapping header with no tab strip, and overflowing focus cannot scroll the pane root.
  Required scenarios: desktop-columns-no-overlap-no-rail-pane-clipping-and-chat-layout

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/columns-layout.ts` on a
  local world with the Chromium desktop-host window. It replaces
  `verification/desktop/scripts/columns.mjs` and
  `verification/desktop/scripts/lib/columns-held.test.mjs`.

## Verification

- `verification/eval/desktop/stories/columns-layout.ts`
