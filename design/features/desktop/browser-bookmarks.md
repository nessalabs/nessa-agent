# Feature: Bookmarks in the browser view

## User intent

Saurav, 2026-12-25: keep a page as a bookmark from a button in the browser's bar that shows only while the pointer is on the bar and never lies over the page's title. Saved sites are not shown in the bar. A page alone in its row of the sidebar's Recents shows a card after 1.5 seconds with what can be done with it, and the next row's card shows at once, as tooltips do.

Issue `#2906`.

## Observations and assumptions

- Command D already splits a chat and Shift Command D summons the panel from anywhere, so the key is Shift Command B. It is in the Mac's File menu, so it is heard while the web page has the keyboard.
- Bookmarks are [kept by the gateway](../gateway/bookmarks.md), and all of them are listed on [their page](bookmarks-page.md).
- The page is a native view placed over the window, so a card or a menu over it uses the [page cover](../../../docs/state/services/desktop/workspace/browser-page-cover.md).
- The sidebar card and the tab strip's card follow one model, `stepCard` in `src/desktop/issues/model/tab-card.ts`. The sidebar card can be entered, so its row tells the model the pointer left only after a short grace.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| BROWSERMARK-001 | Saving a saved address again gives the bookmark it has. Only http and https pages can be saved, and nothing is saved before the bookmarks were read. When the gateway refuses one, because no more are kept, a notice says so. | `src/desktop/browser/model/bookmarks.test.ts`, `src/desktop/browser/application/bookmarks.test.ts` |
| BROWSERMARK-002 | The list an earlier window left in its storage is read entry by entry: an entry that is not a bookmark is left out and the rest are carried over. | `src/desktop/browser/application/bookmarks.test.ts` |
| BROWSERMARK-003 | The bookmark button keeps its room in the bar whether it is seen or not, so the title is cut short before it. It shows while the pointer is on the bar, and stays, filled, on a saved page. | `spec-test: verification/eval/desktop/stories/browser-bookmark-chromium.ts`, `verification/eval/desktop/stories/browser-bookmark-webkit.ts` |
| BROWSERMARK-004 | Pressing the button, Bookmark this page under More, or Shift Command B saves the page and opens its card: name, folder, Remove and Done. A name or folder left blank keeps the one before. Escape leaves the name as it was. The card stays at its button when the window or the sidebar changes width, and the key does nothing while the page is covered. | `spec-test: verification/eval/desktop/stories/browser-bookmark-chromium.ts`, `verification/eval/desktop/stories/browser-bookmark-webkit.ts`, `src/desktop/browser/bookmark-button.test.tsx`, `src/desktop/browser/bookmark-menu.test.tsx`, `src/desktop/workspace/ui/chrome/panel-content.test.tsx` |
| BROWSERMARK-005 | More lists every bookmark by folder, a folder in another by both names, and opens the one chosen in the page's own tab. | `spec-test: verification/eval/desktop/stories/browser-bookmark-chromium.ts`, `verification/eval/desktop/stories/browser-bookmark-webkit.ts`, `src/desktop/browser/bookmark-menu.test.tsx` |
| BROWSERMARK-006 | A row in Recents that is one web page alone shows its card after the pointer rests for 1.5 seconds. While one shows, or just after, the next row's shows at once. The card stays while the pointer is on it or its bookmark card is open, and goes when a row is pressed. | `spec-test: verification/eval/desktop/stories/browser-page-row-card-chromium.ts`, `verification/eval/desktop/stories/browser-page-row-card-webkit.ts`, `src/desktop/issues/ui/page-row-card.test.tsx` |
| BROWSERMARK-007 | A pinned row stands first in Recents and Clear leaves it. Pinning a row changes only the pin. A row dropped into the other group lands at the nearest end of its own. | `src/desktop/issues/model/pinned-spaces.test.ts`, `src/desktop/issues/ui/page-row-card.test.tsx` |
| BROWSERMARK-008 | Asking about a page opens a chat beside it with the address in the field, and sends nothing. | `src/desktop/issues/ui/page-row-card.test.tsx` |
| BROWSERMARK-009 | A cloud page reached through this computer has a passing address. So has any other address of this computer in a cloud page. It cannot be bookmarked, from the bar, More or its row, and asking about it gives the address the cloud knows it by. | `src/desktop/browser/bookmark-menu.test.tsx`, `src/desktop/issues/ui/page-row-card.test.tsx`, `src/desktop/browser/browser-view.test.tsx`, `src/desktop/issues/model/parked-tabs.test.ts`, `src/desktop/browser/browser-forwards.test.ts`, `src/desktop/issues/ui/browser-tab.test.tsx`, `src/desktop/issues/model/general-tabs.test.ts` |
| BROWSERMARK-010 | Copy link puts the page's address on the clipboard and says when it could not. Share is offered only where the system can share, and a share the person cancels is not a failure. | `src/desktop/browser/bookmark-menu.test.tsx` |
| BROWSERMARK-011 | A bookmarked site's icon is kept in this window's storage once the site was visited, so it is there after a restart. It goes when the gateway has removed the last bookmark of that site. All windows share what is in storage. A window adds only icons it has seen itself, takes icons away only when a list arrives from the gateway, and changes nothing while it can't read the bookmarks. A private visit never adds one, and a site never visited keeps the globe: nothing is fetched for it. | `src/desktop/browser/adapters/kept-icons.test.ts`, `src/desktop/browser/model/bookmark-icons.test.ts`; in a real window with `BOOKMARKPAGE-007` |

## Scenarios

- `browser-bookmark-saved-and-opened-chromium` and `-webkit` (`BROWSERMARK-003`, `BROWSERMARK-004`, `BROWSERMARK-005`): save a page from the bar, file and rename it, open it again from More, and measure the title against the button at each width.
- `browser-page-row-card-chromium` and `-webkit` (`BROWSERMARK-006`): rest on one page's row, then the next, and time both cards.

## Not here

Settings for one site, ad blocking and automatic picture-in-picture.
