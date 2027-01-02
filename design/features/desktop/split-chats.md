# Feature: Chats side by side in one tab

## User intent

Saurav, 2026-12-28, with three chats side by side under one Recents entry: "when I scroll down, I no longer see at the top the icon and … the name of the chat", "if I just want to close the middle tab there … it closes the whole thing instead of just the middle portion", "see something is stuck beneath it" of a dragged chat, and "I no longer can add it to the parking". Then: "when I do command W, only that selected pane should have been closed instead of like the whole tab altogether".

## Observations and assumptions

- A project page hid each chat's name and close button because its tab row shows them. Recents draws no tab row while an entry has one tab, so nothing showed them there. In a split the row names one chat at most.
- The tab row held the only place to drop something to park it, so an entry with one tab had none.
- A split belongs to the tab of the chat it was opened from. When that chat closes, the split needs another of its chats to be the tab.
- Closing a terminal's pane does not end the terminal. Closing a browser page's pane closes the page (TABSPLIT-003).

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| SPLITCHAT-001 | Closing a pane, by its button, its menu or ⌘W, closes that pane only. Every other pane stays as it was, in the same tab row and at the same place in it. When the closed pane was the one the tab stood for, another pane that can stand in that place becomes the tab, the one with the keyboard first. A chat that already keeps a split of its own elsewhere is the last choice, and then the page goes to that split, so closing or parking a chat or a terminal loses no saved split. A page is in one place only, so what stood beside it in its own tab is not kept once that tab goes. When none is free to be the tab here, the page follows one that is free to its own project, or show it without a tab when it has none, as an app has not. A project's lead goes to its own project, never into Recents. A parked chat that takes the tab leaves the parking spot. The project's lead keeps its tab. | `src/desktop/issues/adapters/store/split-chats.test.ts`, random runs in `src/desktop/issues/adapters/store/project-places-random.test.ts` |
| SPLITCHAT-002 | Closing the last pane of a chat's or a terminal's tab closes the tab. | `src/desktop/issues/adapters/store/split-chats.test.ts` |
| SPLITCHAT-003 | In a split each chat shows its icon and name at the top once its heading scrolls away, and has its own close button. A chat alone shows them unless a tab row above does. | SPLITCHAT-006's story |
| SPLITCHAT-004 | A chat's buttons end at its own edge. Only the one under the window's own buttons keeps clear of them. What is dragged is drawn over the whole window, its top row too. | `src/desktop/split-panes/ui/stylesheet.test.ts`, SPLITCHAT-006's story |
| SPLITCHAT-005 | One chat, terminal or page of a split is parked by dragging it to the parking spot or with ⌥⌘P, a chat from its menu too; the rest of the split stays, and what had the keyboard keeps it. One press parks one. The spot shows while a tab or a pane is dragged, with or without a tab row. Escape parks nothing, and neither does a drop once the pane shows something else. A project's lead, an unsent chat, another project's chat and what the place may not hold cannot be parked there. | `src/desktop/issues/adapters/store/split-chats.test.ts`, `src/desktop/issues/ui/parked-drag.test.ts`, a page's bar in `src/desktop/issues/ui/pane-drag.test.tsx` |
| SPLITCHAT-006 | In the window, three chats in one Recents entry name themselves, close one by one and park one by one. | `spec-test: verification/eval/desktop/stories/split-chats.ts` |

## Scenarios

- `split-chats-name-close-and-park-one-by-one` (`SPLITCHAT-006`)
