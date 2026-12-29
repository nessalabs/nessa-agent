# Feature: The Bookmarks page

## User intent

Saurav, 2026-12-29: "there's no proper bookmarks table would be nice to have it
there just like browser history a tab where we can see all bookmarks being able
to create folder drag and drop those nicely".

Issue `#3198`. What is kept, and by whom, is [bookmarks kept by the gateway](../gateway/bookmarks.md).
Saving a page from the browser's bar is [bookmarks in the browser view](browser-bookmarks.md).

## Observations and assumptions

- Browser history is a tab opened from More in the browser's bar. Bookmarks open
  the same way and use the same page parts.
- A person drags things a few pixels off. What will happen must be shown before
  the pointer is let go.
- Bookmarks saved before this are in the window's own storage.

## Decisions

- **One list, with folders in it.** Folders open in place. There is no second
  pane, because most people have few folders.
- **A line shows where a carried row lands, a fill shows the folder it goes into.**
  What it shows is what is sent.
- **The window shows a change before the gateway answers,** by the same rules, and
  takes it back with a notice when it is refused.
- **Whatever a drag does, keys and the row's menu do too.**
- **The window forgets an old bookmark only when the gateway has it.**

## Rules

- **BOOKMARKPAGE-001**: Show all bookmarks, under More and Bookmarks, opens the page as a tab.
  Required scenarios: opened-from-more
- **BOOKMARKPAGE-002**: What the window expects of a step is what the gateway makes of it: a folder stays before all it holds, and a step that can't be made changes nothing.
  Required scenarios: every-list-of-up-to-four, a-step-that-cannot-be-made
- **BOOKMARKPAGE-003**: Rows in open folders are shown, one step further in for each folder. Search looks through every folder, by each word in the name or the address.
  Required scenarios: open-folders-are-shown, found-by-every-word
- **BOOKMARKPAGE-004**: A carried row goes into a folder at the middle of its row and beside it at the edges. At the end of a folder, carrying it to the side takes it out. Wherever the pointer is, it lands where the gateway takes it, or nowhere.
  Required scenarios: into-and-beside-a-folder, out-of-a-folder-to-the-side, from-every-point, below-the-last-row, no-deeper-than-folders-go
- **BOOKMARKPAGE-005**: A change shows at once and is sent in order, one at a time. A lost answer is asked for again under the same request. A refused change is taken back with a notice, and the ones after it stay. When the bookmarks can't be read for a moment longer than one try takes, the page says so and keeps showing the last ones it knows, until they are read again.
  Required scenarios: nothing-saved-before-it-was-read, shown-once-until-it-is-kept, sent-in-order, a-refused-change-is-taken-back, a-lost-answer, kept-under-another-id, removed-and-saved-again, cannot-be-read, a-read-that-keeps-waiting
- **BOOKMARKPAGE-006**: Bookmarks kept by the window are carried over once, in their folders. Each is removed there once the gateway has it, and all that are left stay when it refuses them. One whose address the gateway can't keep is left out with a notice.
  Required scenarios: carried-over-once, the-list-moved-meanwhile, an-address-written-another-way, one-the-gateway-cannot-keep, not-again-after-a-stop, made-though-no-answer-came, refused-and-kept-in-the-window
- **BOOKMARKPAGE-007**: In a real window: a folder is made and named, rows are dragged into it, out of it and past each other, Escape puts a carried row back, a key moves a row and keeps the focus, what an agent arranges shows without a reload, and deleting a folder asks first and says how many it holds. A site visited from it shows its icon, also after the window is opened again, and the scroll bar is the slim one of the Chats and History pages.
  Required scenarios: bookmarks-page-chromium, bookmarks-page-webkit
- **BOOKMARKPAGE-008**: On the Bookmarks, History and Chats pages the title, the search and the buttons stay in place while the list scrolls under its own bar. A new search shows its results from the top. A row carried over the title aims at the first row that can be seen.
  Required scenarios: a-search-starts-at-the-top, header-stays-chromium, header-stays-webkit

One change, from the page to the list the gateway keeps:

```mermaid
stateDiagram-v2
    [*] --> Shown: the person drops, names or deletes
    Shown --> Sent: the change before it was answered
    Sent --> Sent: no answer, asked again under the same request
    Sent --> Answered: the gateway made it, revision r
    Answered --> [*]: a list of revision r or newer arrived
    Sent --> TakenBack: refused, or no answer four times
    TakenBack --> [*]: the list without it, and a notice
```

## Scenarios

- `bookmarks-page-chromium` and `-webkit` (`BOOKMARKPAGE-007`): start with an old
  list in the window's storage, arrange it by pointer and by key, let an agent
  arrange it through its tools, search, delete, and open one.

- `bookmarks-header-stays-chromium` and `-webkit` (`BOOKMARKPAGE-008`): scroll a long
  list, find the title where it was, search, and carry a row up to the title.

## Not here

Selecting several rows, sorting by name, and importing from another browser.
