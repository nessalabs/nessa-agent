# Feature: Browser tabs in split view

## User intent

Saurav, 2026-12-22: "right now I think we can't open browser tabs as split tabs. I think we should allow that." Tracked in #2447.

## Observations and assumptions

- In the project view a tab holds panes. A chat or a terminal in the front tab is drawn by the panes; a browser tab was drawn outside them, so it could not be split.
- The three-pane view keeps browser pages in the right panel, which already sits beside the chat. Nothing changes there.
- A page is one live native view, so it can be in one place only. The panes hold the page's id and the project's tabs own the page.
- A chat of the coordinator's own project opened beside the coordinator becomes a tab of its own. That rule is for chats; a page may sit beside the coordinator.
- While the keyboard is inside a native page, ⌘W and ⌘L reach the window through the macOS app menu. Windows and Linux have no such menu, so there Control-W and Control-L work once the window has the keyboard, as before.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| TABSPLIT-001 | A page is in at most one tab's panes. While it is a pane of another tab it has no tab of its own in the strip. | `src/desktop/issues/model/page-panes.test.ts`, random runs in `src/desktop/issues/adapters/store/project-tabs-root.test.ts` |
| TABSPLIT-002 | A browser tab in front is drawn by the panes as a chat is: another chat, terminal or page opens beside it, and it opens beside them. The three-pane view shows no page panes: leaving the project view keeps the split with its project. | `src/desktop/issues/adapters/store/page-panes-root.test.ts`, `src/desktop/issues/ui/pages-in-projects.test.tsx` |
| TABSPLIT-003 | Closing a page's pane closes the page. Closing the tab that holds it closes the page too. Another thing opened in its pane's place gives the page its own tab back. Open as a tab moves it out to its own tab. | `src/desktop/issues/adapters/store/page-panes-root.test.ts` |
| TABSPLIT-004 | A page that moves between a tab and a pane stays loaded, with its history and what was typed in it. | `src/desktop/browser/page-slot.test.tsx` |
| TABSPLIT-005 | Dragging a browser tab onto a pane's side opens it there, and onto the pane's middle in its place. The page beside shows its own controls in one bar with Open as a tab and Close. | `spec-test: verification/eval/desktop/stories/browser-tab-split.ts` |
| TABSPLIT-006 | A press inside a page, or in a frame inside it, focuses the pane that shows it, so the keys that act on the focused pane (⌘W, ⌘L) act on that page and not on the chat beside it. A page that focuses a frame by itself, while the keyboard is elsewhere, takes nothing. A frame inside a closed shadow root cannot be seen, so a press there goes unreported. | `src/desktop/browser/browser-page-script.test.ts`, `src-tauri/src/preview_pane/everyday/tests.rs`; driven by TABSPLIT-005's story |

## Scenarios

- `browser-tab-beside-a-chat` (`TABSPLIT-005`)
