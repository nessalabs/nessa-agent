# Local pane close, replace, and identity isolation

## User intent

Opening a replacement pane beside an existing pane assigns it a distinct pane
key, closing the replacement pane restores focus to the original pane without
resurrecting the closed pane, and the original pane remains interactive.

Sources, each quoted where a rule below rests on it:

- [Close, switch, reopen, and restore tabs](../../../docs/state/services/desktop/chat/close-switch-reopen-and-restore-tabs.md):
  pane/tab lifetime isolation across close and restore transitions.
- [Open, split, resize, and close panes](../../../docs/state/services/desktop/workspace/open-split-resize-and-close-panes.md):
  distinct pane identity and focus restoration on close.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/local-tab-lifetimes.mjs`).

## Observations and assumptions

- Runs in the Chromium desktop-host window against a local gateway and mock
  Codex.

## Requirements

- **TABLIFE-001**: Opening a split replacement pane, closing it, and switching conversations preserves original pane identity and leaves the original pane interactive.
  Required scenarios: local-pane-close-replace-and-identity-isolation

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/local-tab-lifetimes.ts` on
  a local world with the Chromium desktop-host window and mock Codex. It
  replaces `verification/desktop/scripts/local-tab-lifetimes.mjs`.

## Verification

- `verification/eval/desktop/stories/local-tab-lifetimes.ts`
