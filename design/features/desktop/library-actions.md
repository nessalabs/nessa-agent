# Library actions: folders, menus and where artifacts are

## User intent

The Library lists every artifact, but a person could only open one, go to its
chat or delete it, and only from a small ⋯ button. Saurav asked for folders,
right-click menus, a way to see what is online, and a quiet look:

- "no globe or cloud icons on the cards", a grey word instead.
- One filter menu at a time.
- Right-click for New artifact and New folder.

The agreed look is the "Library" states of the
[mock](https://claude.ai/artifact/EapuWRqJ8Jj4J6xq6pg6nw).

## Sources

- What a screen reads from Nessa Cloud: [cloud contract](cloud-contract.md)
  (CLOUDUI rules). Folders follow the same port shape.
- The listing: [artifact library](../gateway/artifact-library.md) (LIBRARY rules).
- Models: `src/desktop/library/model/`. Ports: `src/desktop/library/application/`.

## Observations and assumptions

- A folder is on one computer. It is either in one project or in none, and it
  holds artifacts, never folders.
- An artifact is in at most one folder. A row says which.
- A computer that cannot keep folders answers `not_available`. The window then
  offers no folders. Until the gateway part (G6) is merged, every real gateway
  is like that.
- A row's place comes from two reads: which of these artifacts are published, and
  their copy states. Either can be missing or late, for all rows or for one.

```mermaid
sequenceDiagram
    participant P as Person
    participant W as Library
    participant S as Folder source
    participant L as Artifact listing
    P->>W: drops Trip planner on Trips
    W->>S: move, with a new id
    Note over W: the card dims
    S-->>W: done
    Note over W: the window remembers the move
    W->>L: lists again
    Note over W: the old rows stay on screen, so without the memory the card would come back
    L-->>W: rows that say the new folder
    Note over W: the memory is dropped
```

## Who owns what

| Fact | Owner |
| --- | --- |
| Which folders exist, and what is in them | the folder source, on each computer |
| Tab, open project, open folder, Where, which name is being typed | `model/library-place.ts` |
| What a finished move did until the next listing | `MovedRows` in `model/library-folders.ts` |
| Published, synced or only here | `cloud/model/copies.ts` over the two reads |
| Whether a change may be sent, and its id | `cloud/model/held.ts` |
| Whether syncing is on | the copies source (`standing`) |
| Turning syncing on or off, with its password | Settings › Accounts |
| Where the Library was asked to open, for this visit | `workspace/model/sidebar-view.ts` |
| Which artifact is open | not here; the workspace |

A menu's items are written once and drawn as a dropdown or a right-click menu
(`src/desktop/ui/menu`); the content around them says which. The design system
draws that content itself in an open artifact's ⋯ menu, so the items there are
wrapped in `DropdownMenuItems`.

## Requirements

- **LIBACT-001** [property]: The open folder is one the last read of folders holds, opened from a screen that draws it. A name is typed only where folders are drawn. New folder goes to that screen first.
  Required scenarios: every-place, lost-folder-is-caught, naming-elsewhere-is-caught, new-folder-from-anywhere
- **LIBACT-002**: An artifact is left out of a list only when its folder's tile is on the same screen. A project's page draws that project's folders, the Artifacts tab draws the others, and Recents draws none. Once a search or a filter narrows the list, it looks inside every folder.
  Required scenarios: folders-of-a-place, narrowed-is-flat, hidden-only-by-its-tile
- **LIBACT-003** [property]: A finished move is never shown undone, whatever order the change, the listings and other windows' moves arrive in.
  Required scenarios: every-order-of-moves, no-memory-is-caught, early-listing-is-caught
- **LIBACT-004**: An artifact can go to a folder on its own computer that is in no project or in the artifact's project, and out of its folder. Something shared by another person cannot be moved. Deleting a folder keeps its artifacts. Every one of these works by pointer and by keyboard, and focus stays in the list. A refused change says so, with the name that was typed, also to a person who has left the Library.
  Required scenarios: refused-name-is-said, where-it-may-go, deleted-folder-keeps-its-artifacts, gone-or-away, refused-after-leaving, folders-by-pointer-and-keyboard
- **LIBACT-005**: The line under a title says "Published" when the artifact is online, or "Only here" when syncing is on and this one is not synced. It says nothing when it is synced, when the Where filter already says so, when the state is not known, or when another person shared it. No icon says it.
  Required scenarios: one-word, shared-rows
- **LIBACT-006**: Where lists published, synced or only-here artifacts. Only the choices whose part is there are offered. A place that was not read is never shown as an empty list, a read that failed while Where is chosen says so with a way to try again, and no further page is listed until the rows on screen have a place. Places are asked at most a hundred at a time, once for each row, and again after a change. One press on another filter closes the open menu and opens that one.
  Required scenarios: unknown-is-not-nothing, syncing-known, one-part-only, failed-again, only-new-rows, pages-wait-for-places, late-answer-after-a-change, asked-and-not-there, where-filter-and-one-menu
- **LIBACT-007**: Right-click on a card and its ⋯ button offer the same actions, and only those its state allows.
  Required scenarios: menu-by-state, same-menu-by-right-click
- **LIBACT-008**: The Library can be opened from elsewhere in the window on a tab with Where already chosen and nothing else narrowing it. Opened any other way, it starts on Recents each time.
  Required scenarios: open-filtered, opened-from-elsewhere
- **LIBACT-009**: "Copy from a link…" is in the page's right-click menu and under the + button when the window can read published pages, and only on the Library's own tabs, since a copy goes to no project and no folder. Once the copy is made, the box closes and the Artifacts tab is listed again with nothing narrowing it. The copy then opens in a tab of its own, unless the person has gone somewhere else first, the copy cannot be read, or the window has no tabs to open it in. Closing the box puts focus on the + button.
  Required scenarios: only-where-it-lands, copied-once, copy-opens, copy-box-by-pointer-and-keyboard, copy-box-in-webkit
- **LIBACT-010**: Leaving a page's settings goes back to where the person was in the Library: the same tab, project, folder, search and filters.
  Required scenarios: back-where-it-was

## Cost

With r rows drawn and f folders: a render is O(r + f) and a card's menu is O(f). Each of the
two place reads costs O(new rows / 100) calls a page. Filtering by Where happens in
the window, so a rare place can read the whole listing, a page at a time.

## What changes without any folder or cloud part

- Right-click works on a card, and the page's right-click menu has nothing to show.
- Recents says "Updated 2h ago". An empty Library says "No artifacts yet."
- One press on another filter closes the open menu and opens that one.
- On a narrow page the search field has its own row, the filters wrap, and list
  titles are shown. List rows start 6 px further in, in line with folder tiles.
- The Library's buttons show a ring when the keyboard reaches them.

## Limits

- With Where on Anywhere, a place that could not be read again leaves the last
  word it knew, and says nothing.
- Leaving a new folder's name unchanged, or pressing Escape, still makes "New
  folder". It can be renamed or deleted at once.
- On a phone, a folder inside a project shows the project as its way back, not
  the Library as well.

- With several computers connected, New folder makes it on the first one the
  window can read, which is this computer when it is one of them. An artifact on
  another computer cannot go in it. Choosing the computer is left until a person
  asks for it.

## Alternatives

- Asking the gateway for "artifacts in no folder". An artifact in a project's
  folder would then vanish from the Artifacts tab, where that folder is not
  drawn. The window hides only what a tile on screen holds.
- Keeping type and person filters inside the open level. A person who looks for
  images wants all of them, not the ones outside folders.
- Showing a move before it is done. A refused move would jump back.
- A count on each folder. It costs a read for each folder, and the thread that
  owns the listing left it out.

## Plan

The gateway's folder methods (G6) and page settings (D3) come later. G6 adds an
adapter that keeps `cloud/testing/part-contract.ts`, and maps a row's folder to
`folderId`. D3 passes `pageSettings` in the row actions. G6 also passes New artifact, which needs a gateway method that makes one.

## Verification

`library-place.test.ts` and `library-folders.test.ts` search every order of
events within their bounds with the real reducers, and four broken variants must
each fail. The window stories are `library-folders-by-hand`,
`library-where-filter`, `library-copy-from-link` and `library-right-click` in
`verification/eval/desktop/stories`. The first three run on sample data, because no
gateway keeps folders or publishes yet; the last runs on a real gateway. The box
itself is owned by [building together](building-together.md) (BUILDUI-005).
