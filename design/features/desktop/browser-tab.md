# Browser tab in the right panel

## User intent

Opening a Browser tab from Pane actions shows its address bar in the right panel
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

- **BROWTAB-001**: Opening a Browser tab from Pane actions shows it in the right panel and reports `desktop-browser` as front via `read_window`, toggling the panel hides and restores the exact same tab, and pressing Delete on the focused tab closes it and removes it from the panel snapshot.
  Required scenarios: browser-tab-open-hide-restore-and-close
- **BROWTAB-002**: The browser view loads with the first browser tab, not with the window: while its code loads, the front browser tab shows an empty busy panel and a background browser tab shows nothing; a failed load shows the window's failure card on the front tab only, and each other browser tab shows its own card when brought to front; Try again opens a fresh window, where a new browser tab loads the view, in Chromium and WebKit.
  Required scenarios: browser-tab-cold-load, browser-tab-cold-load-webkit
- **BROWTAB-003**: A browser page stays open while its tab is out of sight, whichever tab, project, Recents row or place is shown instead. Coming back draws the same live page and loads nothing. It is let go only when its tab closes, when it has been out of sight for an hour, or when more than ten pages are open and it has been out of sight the longest (Saurav, 2026-12-28: "if i create a new tab and go back it takes so much to load that website again").
  Required scenarios: browser-pages-kept-chromium, browser-pages-kept-webkit
- **BROWTAB-004**: A page whose place is not on screen may ask for a new tab, but the tab opens behind in that page's own place and changes nothing on screen.
  Check: `src/desktop/issues/ui/kept-pages.test.tsx`.
- **BROWTAB-005**: A page that stops working while out of sight is let go without a failure screen, and loads again when its tab is shown.
  Check: `src/desktop/browser/browser-view.test.tsx`.

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/browser-tab.ts` on a local
  world with the Chromium window and mock Codex. It replaces the stress step
  `browserTab`.

## Verification

- `verification/eval/desktop/stories/browser-tab.ts`
- BROWTAB-002: `verification/eval/desktop/stories/browser-tab-cold-load.ts` (Chromium) and `browser-tab-cold-load-webkit.ts` (WebKit, full tier), flow in `verification/eval/desktop/cold-load.ts`: the browser view's chunk is held, then refused, then let through, and Try again's fresh window loads it.
- BROWTAB-003: `verification/eval/desktop/stories/browser-pages-kept-chromium.ts` and `browser-pages-kept-webkit.ts`, flow in `verification/eval/desktop/browser-pages-kept.ts`; places and closing in `src/desktop/issues/ui/kept-pages.test.tsx`; the hour and the ten in `src/desktop/browser/browser-residency.test.ts`.
