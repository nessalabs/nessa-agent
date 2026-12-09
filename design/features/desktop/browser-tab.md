# Browser tab in the right panel

## User intent

Opening a Browser tab from Pane Actions shows its address bar in the right panel
and reports the tab as front to an agent reading the window; hiding and restoring
the right panel preserves the same browser tab, and pressing Delete on the focused
tab closes it and removes it from the window snapshot.

Sources, each quoted where a rule below rests on it:

- [Browser tab preview](../../../docs/state/services/desktop/workspace/browser-tab-preview.md):
  opening, hiding, restoring, and closing a browser tab in the right panel while
  keeping the window snapshot in sync.
- Tracking issue `#1974` (`#2045`, replacing the `browserTab` stress step).

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner,
  with a mock Codex agent calling `nessa-agents` `read_window`.

## Requirements

- **BROWTAB-001**: Opening a Browser tab from Pane Actions shows it in the right panel and reports `desktop-browser` as front via `read_window`, toggling the panel hides and restores the exact same tab, and pressing Delete on the focused tab closes it and removes it from the panel snapshot.
  Required scenarios: browser-tab-open-hide-restore-and-close

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/browser-tab.ts` on a local
  world with the Chromium window and mock Codex. It replaces the stress step
  `browserTab`.

## Verification

- `verification/eval/desktop/stories/browser-tab.ts`
