# Desktop window beside panes, sidebar parking, flat surface, and headers

## User intent

Folding the sidebar parks it from assistive technology, opening a new pane
beside draws two panes separated by a single vertical hairline with proper right
gutters, no tab strip, transparent unified titlebar, and one non-overlapping
header per chat (both beside the session list and with panes alone), names a
new session beside in its header, closes cleanly with `ControlOrMeta+W`, and
re-shows the hidden session list when choosing its channel in the sidebar.

Sources, each quoted where a rule below rests on it:

- [Open, split, resize, and close panes](../../../docs/state/services/desktop/workspace/open-split-resize-and-close-panes.md):
  beside panes, flat surface hairline, unified headers, and closing panes.
- [Fold, reveal, and resize side columns](../../../docs/state/services/desktop/workspace/fold-reveal-and-resize-side-columns.md):
  sidebar parking, panes-alone mode, and channel click revealing the session list.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/stress-steps/window.mjs`).

## Observations and assumptions

- Runs in the Chromium desktop-host window against a local gateway and mock
  Codex.

## Requirements

- **WINPANE-001**: Folding the sidebar hides it from assistive technology, beside panes share one flat surface with a vertical hairline and non-overlapping headers, new sessions beside name themselves, and choosing a channel re-opens a hidden session list.
  Required scenarios: window-beside-panes-sidebar-parking-flat-surface-and-headers

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/window-panes.ts` on a
  local world with the Chromium desktop-host window and mock Codex. It replaces
  `verification/desktop/scripts/stress-steps/window.mjs`.

## Verification

- `verification/eval/desktop/stories/window-panes.ts`
