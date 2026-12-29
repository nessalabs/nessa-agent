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
- **BROWTAB-003**: A browser page stays open while its tab is out of sight, whichever tab, project, Recents row or place is shown instead. Coming back draws the same live page and loads nothing. It is let go when its tab closes, or when the pages kept out of sight no longer fit in 1 GB of memory: then the one left longest ago goes first, never the one left last nor one that plays sound. Time alone lets nothing go. Where a page's memory cannot be read (Linux and Windows), ten are kept (Saurav, 2026-12-28: "if i create a new tab and go back it takes so much to load that website again"; "up to a certain memory or resource uses, we keep it ready and we don't let it go"; "make this 1 GB at most").
  Required scenarios: browser-pages-kept-chromium, browser-pages-kept-webkit
- **BROWTAB-004**: A page whose place is not on screen may ask for a new tab, but the tab opens behind in that page's own place and changes nothing on screen.
  Check: `src/desktop/issues/ui/kept-pages.test.tsx`.
- **BROWTAB-005**: A page that stops working while out of sight is let go without a failure screen, and loads again when its tab is shown, also when it is shown before the window noticed. If it stops again, the failure screen shows.
  Check: `src/desktop/browser/browser-view.test.tsx`.
- **BROWTAB-006**: While a page plays sound, the sidebar row of its project, app or Recents place shows the speaker, whatever is on screen.
  Check: `src/desktop/issues/ui/kept-pages.test.tsx`.
- **BROWTAB-007**: An agent acts only on a page of the place on screen. A page that stays open out of sight is not published, and the host refuses to act on it.
  Check: `src-tauri/src/preview_pane/agent.rs`.
- **BROWTAB-008**: A page that was let go to make room comes back looking as it was left: its last picture and its bar color show at once, and the page loads over them. They go when the page moves to another address, when its tab is left, or after ten seconds. A page shown again before it was let go stays.
  Required scenarios: browser-pages-kept-chromium, browser-pages-kept-webkit
  Check: `src/desktop/browser/model/left-page.test.ts`, `src/desktop/browser/browser-view.test.tsx`.
- **BROWTAB-009**: On macOS a page that has painted nothing yet is see-through, so the area under the bar has the window's own color, or the last picture, never WebKit's gray or white. From its first paint, or once it has loaded, it is opaque (Saurav, 2026-12-29: "the header is of different color and there's nothing underneath it").
  Check: `src/desktop/browser/browser-page-script.test.ts`, `src-tauri/src/preview_pane/everyday/tests.rs`.

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/browser-tab.ts` on a local
  world with the Chromium window and mock Codex. It replaces the stress step
  `browserTab`.

## Verification

- `verification/eval/desktop/stories/browser-tab.ts`
- BROWTAB-002: `verification/eval/desktop/stories/browser-tab-cold-load.ts` (Chromium) and `browser-tab-cold-load-webkit.ts` (WebKit, full tier), flow in `verification/eval/desktop/cold-load.ts`: the browser view's chunk is held, then refused, then let through, and Try again's fresh window loads it.
- BROWTAB-003: `verification/eval/desktop/stories/browser-pages-kept-chromium.ts` and `browser-pages-kept-webkit.ts`, flow in `verification/eval/desktop/browser-pages-kept.ts`; places and closing in `src/desktop/issues/ui/kept-pages.test.tsx`; the room and the order in `src/desktop/browser/browser-residency.test.ts`; the size of the room in `src-tauri/src/preview_pane/memory.rs`.
