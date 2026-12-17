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
- **BROWTAB-002**: The browser view loads with the first browser tab, not with the window: while its code loads, the front browser tab shows an empty busy panel and a background browser tab shows nothing; a failed load shows the window's failure card on the front tab only, and each other browser tab shows its own card when brought to front, in Chromium and WebKit. As built, Try again after a failed browser view load does not recover in Chromium: the browser view chunk is fetched twice (a module preload and the import), and once both fail a later import of the same address never settles (#2300).
  Required scenarios: browser-tab-cold-load, browser-tab-cold-load-webkit

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/browser-tab.ts` on a local
  world with the Chromium window and mock Codex. It replaces the stress step
  `browserTab`.

## Verification

- `verification/eval/desktop/stories/browser-tab.ts`
- BROWTAB-002: `verification/eval/desktop/stories/browser-tab-cold-load.ts` (Chromium) and `browser-tab-cold-load-webkit.ts` (WebKit, full tier), flow in `verification/eval/desktop/cold-load.ts`: the browser view's chunk is held, then refused, then let through.
