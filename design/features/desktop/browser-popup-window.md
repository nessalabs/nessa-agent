# A site's own window in the browser

## Outcome

Saurav, 2026-12-25: "for those new windows floating nice that it shows there but it shows without any windows like border or something like close button ... so if I wanted to close a stuck floating window I can close that also."

When a page opens a window of its own, such as Google's sign-in, it floats over that page as a window: a title bar with the address it is really on, a border, rounded corners, and a close button.

## Shape

- A browser page is a native view drawn above the window's HTML. HTML can only frame such a view where no other native view covers it. So while a pop-up is open, the page under it is swapped for its picture by the [page cover](../../../docs/state/services/desktop/workspace/browser-page-cover.md), as it is under a menu or the [link pop-up](link-preview.md). The page keeps running.
- Every native view in the browser is placed the same way: an HTML slot, the cover that swaps the view for its picture, and `place`. A pop-up is a second user of that hook (`use-page-cover.ts`), not a second copy of it.
- The host owns which pop-ups are open and their pages. The window owns where they are drawn.
- The title bar is Nessa's, never the page's: a stuck, blank or loading page can't cover it or stop its close button.

| Fact | Owner |
| --- | --- |
| Which pop-ups a page has open, oldest first, and the size each asked for | `Popups` in `src-tauri/src/preview_pane/popup.rs`, sent whole on `nessa://browser-popup` |
| Where a pop-up is drawn | its slot in `src/desktop/browser/popup-window.tsx` |
| Whether a pop-up is swapped for its picture | its own `usePageCover` |
| The address in the title bar | the native view, read every 800 ms |

## Order

| Event | What happens |
| --- | --- |
| A page opens a window | The host makes the view hidden and sends the list. The frame mounts unseen, the page under it is pictured and hidden, then the frame shows and the view is placed in it. |
| A pop-up opens another | The newest is framed. The one under it is hidden until the newest goes. |
| A menu or a dialog comes over the pop-up | The pop-up is pictured and hidden, and comes back after, as a page does. |
| Close is pressed | The host closes that view by its number. The page that opened it sees `closed` turn true, as after `window.close()`. |
| Close is pressed as the page closes itself | The second close finds nothing and changes nothing. |
| The tab goes behind another | Both views are hidden. The page keeps its picture, and the pop-up comes back over it with the tab. |
| The tab closes, parks or signs out | The host drops its pop-ups with it and sends the empty list. |
| The window asks about a pop-up that is gone | The host sends its list again, so a frame never outlives its window. |

## Rules

| Rule | Statement | Evidence |
| --- | --- | --- |
| POPWIN-001 | A window a page opens is framed over that page, with the address of the page it shows, a close button, and a size no larger than it asked for or than the page has room for. The page's own view is out of its way before the frame shows. | `spec-test: verification/eval/desktop/stories/browser-popup-window.ts` |
| POPWIN-002 | Close closes that window and no other, also while its page is loading or answers nothing, and the page under it comes back. | `spec-test: verification/eval/desktop/stories/browser-popup-window.ts`, `src/desktop/browser/popup-window.test.tsx` |
| POPWIN-003 | With several open, the newest is shown and the one under it returns when it goes. | `src/desktop/browser/popup-window.test.tsx` |
| POPWIN-004 | A menu or dialog over the pop-up is seen over it, and what the pop-up stands on never hides it. | `src/desktop/browser/browser-viewport.test.ts`, `spec-test: verification/eval/desktop/stories/browser-popup-window.ts` |
| POPWIN-005 | A long address is cut at its start, so the site's real name stays readable. | `spec-test: verification/eval/desktop/stories/browser-popup-window.ts` |
| POPWIN-006 | What a pop-up reads or shows is never written down as a visit of the page that opened it. | `src-tauri/src/preview_pane/popup.rs` |

## Not checked in the cloud

The native half on a Mac: that the view sits inside the frame, that Google's sign-in completes, and that a page learns its pop-up was closed.

A link pop-up kept as a tab while a site's own window is open may show that window's frame up to 1.5 seconds late.
