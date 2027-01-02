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
- **BROWTAB-003**: A browser page stays open while its tab is out of sight, whichever tab, project, Recents row or place is shown instead. Coming back draws the same live page and loads nothing. It is let go when its tab closes, or when the pages kept out of sight no longer fit in 4 GB of memory: then the one left longest ago goes first, never the one left last nor one that plays sound. Time alone lets nothing go. Where a page's memory cannot be read (Linux and Windows), ten are kept (Saurav, 2026-12-28: "if i create a new tab and go back it takes so much to load that website again"; "up to a certain memory or resource uses, we keep it ready and we don't let it go"; 2026-12-29: chose 4 GB over 1 GB, because one page alone can take 0.9 GB).
  Required scenarios: browser-pages-kept-chromium, browser-pages-kept-webkit
- **BROWTAB-004**: A page whose place is not on screen may ask for a new tab, but the tab opens behind in that page's own place and changes nothing on screen.
  Check: `src/desktop/issues/ui/kept-pages.test.tsx`.
- **BROWTAB-005**: A page that stops working while out of sight is let go without a failure screen, and loads again when its tab is shown, also when it is shown before the window noticed. If it stops again, the failure screen shows.
  Check: `src/desktop/browser/browser-view.test.tsx`.
- **BROWTAB-006**: While a page plays sound, the sidebar row of its project, app or Recents place shows the speaker, whatever is on screen.
  Check: `src/desktop/issues/ui/kept-pages.test.tsx`.
- **BROWTAB-007**: An agent acts only on a page of the place on screen. A page that stays open out of sight is not published, and the host refuses to act on it.
  Check: `crates/nessa-browser-desk/src/desk/tests.rs`.
- **BROWTAB-008**: A page that was let go to make room comes back looking as it was left: its last picture and its bar color show at once, and the page loads over them. The picture goes when the page moves to another address, when its tab is left, or after ten seconds; the color then follows the page as always. A page that is shown again, plays sound, or became the one left last while it is being pictured stays. Only the ten newest pictures are kept, in memory alone. Signing out of all sites, closing the tab and leaving private browsing leave neither picture nor color.
  Required scenarios: browser-pages-kept-chromium, browser-pages-kept-webkit
  Check: `src/desktop/browser/model/left-page.test.ts`, `src/desktop/browser/left-pages.test.ts`, `src/desktop/browser/browser-residency.test.ts`, `src/desktop/browser/browser-session.test.ts`, `src/desktop/browser/browser-view.test.tsx`.
- **BROWTAB-009**: On macOS a page that has painted nothing yet is see-through, so the area under the bar has the window's own color, or the last picture, never WebKit's gray or white. From its first paint, or once it has loaded, it is opaque. Until then it also gives no picture, so nothing blank is kept as its last look (Saurav, 2026-12-29: "the header is of different color and there's nothing underneath it").
  Check: `src/desktop/browser/browser-page-script.test.ts`, `src-tauri/src/preview_pane/everyday/tests.rs`.

### Letting a page go

One owner, `BrowserResidency` in `src/desktop/browser/browser-residency.ts`. A
page chosen to go is `leaving` while its picture is taken (two seconds at most).
Only one page leaves at a time; the next is chosen once it has gone or stayed.
When the picture is done, or failed, the owner asks its rule again: the page
goes only if it is still the one to go.

| While it is leaving | What happens | Check in `browser-residency.test.ts` |
| --- | --- | --- |
| nothing | it goes, and its picture is kept | `farewell` |
| its tab is shown, or shown and left again | it stays | `stays` |
| it plays sound | it stays | `stays` |
| the page left after it is shown | it is now the one left last, and stays | `stays` |
| its tab closes, or it stops working | it is gone already; nothing is kept | `stays` |
| another page no longer fits either | it waits, and goes next if it still must | `one-by-one`, `next` |
| the person signs out of all sites | it closes, and no picture is kept | `signed-out-while-leaving` in `browser-view.test.tsx` |

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/browser-tab.ts` on a local
  world with the Chromium window and mock Codex. It replaces the stress step
  `browserTab`.

## Verification

- `verification/eval/desktop/stories/browser-tab.ts`
- BROWTAB-002: `verification/eval/desktop/stories/browser-tab-cold-load.ts` (Chromium) and `browser-tab-cold-load-webkit.ts` (WebKit, full tier), flow in `verification/eval/desktop/cold-load.ts`: the browser view's chunk is held, then refused, then let through, and Try again's fresh window loads it.
- BROWTAB-003: `verification/eval/desktop/stories/browser-pages-kept-chromium.ts` and `browser-pages-kept-webkit.ts`, flow in `verification/eval/desktop/browser-pages-kept.ts`; places and closing in `src/desktop/issues/ui/kept-pages.test.tsx`; the room and the order in `src/desktop/browser/browser-residency.test.ts`; the size of the room in `src-tauri/src/preview_pane/memory.rs`.
