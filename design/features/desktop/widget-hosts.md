# Widget hosts

## User intent

A widget card opens a tab in its chat's right panel without adding a pane,
opens in the full window over the panes, routes Escape through nested detail
views before returning to panes and focusing the composer, closes cleanly on
Close or Cmd/Ctrl+W without closing panes, transitions to the Agents overview
on Shift+Cmd/Ctrl+A, and returns focus to the composer when the last panel tab
closes.

Sources:

- [Desktop workspace state](../../../docs/state/services/desktop/README.md)
- [Desktop verification](../../../docs/state/feature-verification.md)

## Requirements

- **WIDGET-001**: Widget cards open in the right panel and full window, route Escape through nested details before returning to panes, preserve panes on window close, and return focus to the composer.
  Required scenarios: widget-card-panel-window-escape-and-focus

## Plan

- [x] `spec-test` Eval story exercising the sample trail widget across card, right panel, full window, nested detail Escape steps, window close shortcuts, and panel close focus return.

## Verification

- `verification/eval/desktop/stories/widget-hosts.ts`
