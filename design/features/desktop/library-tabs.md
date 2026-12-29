# Library tabs

## User intent

Saurav, 2026-12-22:

- 06:45Z: an artifact opened from the Library opens full size as a tab, not in
  a window over the page. Show chat brings its chat beside it. If that chat was
  deleted, Show chat starts a new one.
- 06:47Z: web pages open as tabs beside them too.
- 08:38Z: Show chat and Hide chat are one plain chat bubble with no words, kept
  apart from the comments button.

The Library is a Space ([spaces.md](../issues/spaces.md)): its page is the home,
and what is opened from it sits in tabs beside it. This feature draws that
Space with the tab strip projects already have.

## Observations and assumptions

- Tabs exist in the Issues layout only. The other two layouts have no tab
  strip, so there the Library opens an artifact as it did.
- The artifact is known by its own id, on the computer that keeps it. Its chat
  is a fact about it that can go away.
- A chat missing from the list may be archived, not loaded yet, or deleted. Only
  its computer knows which, so the window asks it. No answer says nothing.

## State and events

An artifact tab holds the newest version it has seen of its artifact, how it is
being read (viewing or editing, outline, comments), which chat stands beside it
and whether that chat is shown, and whether the artifact is gone. The strip and the
front belong to the tab store, as for every Space. Where the Library's own page
stands (tab, folder, filter) belongs to [library actions](library-actions.md).

| Event | Result |
| --- | --- |
| Open an artifact on the Library page, or in the Artifacts tab | its tab comes to the front, opened first if it was not |
| Open one while a New tab is in front | it takes the New tab's place |
| Open one that is open already, from a New tab | its tab comes to the front and the New tab goes |
| Press Library in the sidebar | the Library shows with the tab that was in front |
| Press Library while the Library shows | the Library page comes to the front |
| Show chat | the chat stands beside the artifact in the same tab |
| Show chat, and the chat is known to be deleted | a new chat about this artifact stands there |
| Its computer has not answered about the chat | the bubble is off and says so, and no new chat starts |
| The chat exists but is not in the person's list, such as an archived one | the bubble is off and says so, and no new chat starts |
| Something else is opened beside that chat | it opens in its own place; the chat's place is one pane |
| The chat beside the artifact is deleted | the chat's place closes; Show chat then starts a new one |
| The artifact is deleted | its tab stays and says so until it is closed; with its chat deleted too, there is no bubble |
| Command-N while the Library shows | Tasks comes forward with the New task dialog |
| A question asked in a Library web page's address bar | its chat opens as a tab in the Library |

## Requirements

- **LIBTAB-001** [property]: An artifact has at most one tab in the Library. Opening it again, from any place and while any tab is in front, brings that tab to the front and leaves no New tab behind it.
- **LIBTAB-002** [property]: Closing an artifact's tab gives the front to its right neighbour, else its left, else the Library page. The Library page has no close button and never leaves.
- **LIBTAB-003** [property]: Show chat shows the chat the artifact was made in while that chat exists. A new chat starts only when its computer says the artifact is in no chat, because its chat was deleted or it was taken out of it, only when a person asks, and at most one at a time for each artifact tab. The first message in it carries the artifact, and later ones do not; if that message is refused and let go, the next one carries it.
- **LIBTAB-004** [property]: Moving between tabs keeps how each artifact was being read and whether its chat was shown.
- **LIBTAB-005** [test]: The New tab in the Library offers Artifacts and Web browser and nothing else. Artifacts lists what the Library page lists, and choosing one opens it in the New tab's place.
- **LIBTAB-006** [test]: A web address opened in the Library is a tab beside the artifacts, with its own back, forward and address.
- **LIBTAB-007** [test]: The chat bubble says Show chat or Hide chat to a screen reader, and the strip, the bubble and the page all work by keyboard, and what takes the focused control away gives the focus to the tab in front or to the bubble. That is for a person whose last input was a key: opening the Library or an artifact by pointer moves the focus to no tab.
- **LIBTAB-008** [test]: Opening an artifact from the Library marks it opened, as before, so Recents orders by it. The Library page asks again each time it comes back to the front.
- **LIBTAB-009** [test]: While the Library has tabs open, Recents in the sidebar has one row for them, with how many there are and a Close that closes them all.
- **LIBTAB-010** [test]: When an artifact's chat is deleted while its tab is open, the tab asks its computer for the artifact again. An artifact that was kept stays readable and offers a new chat, and one that went with its chat says that it is gone. An artifact in no chat opens from the Library the same way, and is read there without Edit until a chat has it.
- **LIBTAB-011** [test]: Something elsewhere in the app that opens the Library at one of its tabs or filters shows the Library page there, once, and leaves the tabs beside it open.
- **LIBTAB-012** [test]: The chat beside an artifact is one pane. Whatever is opened beside it opens in its own place instead, as it would from an artifact whose chat is hidden, and the artifact keeps its chat. A chat dropped at its edge changes nothing, and changing workspace leaves the artifact in front with that one pane. A hidden chat is in no pane, so its news stays unread.
- **LIBTAB-013** [test]: On the Library page, Filter and the grid and list switch stand at the right end of the row of tabs, the switch ending where the row above it ends, at every window width. No tab's name is cut. When the row has no room for the tabs and the chosen filters, Filter and the switch go on a line of their own, still at the right (Saurav, 2026-12-29: "in the library have the filter to the right try to make that responsive").
- **LIBTAB-014** [test]: While the Library page is in front, the window draws no Add, in its title bar or at the end of the strip, so the page's own New is the one button there that makes something. The main button at the right end of the title's row says New on Projects, in the Library and in a project's Artifacts tab; on Projects a screen reader hears New project. Add is drawn again while any tab beside the page is in front, a parked one opened over it too, and Command-T opens a New tab from the page either way (Saurav, 2026-12-29: "It just looks off because there's two add buttons", then, with a picture of Projects: "i guess kinda like this", "just say new there in projects as well as artifact").

Where each rule is checked:

- LIBTAB-001, LIBTAB-002, LIBTAB-004, LIBTAB-008, LIBTAB-010: `library-artifacts-as-tabs`, in a real window on a real gateway.
- LIBTAB-005, LIBTAB-006, LIBTAB-007: `library-new-tab-by-keyboard`, the same way.
- LIBTAB-013: `library-bar-keeps-right-chromium` and `library-bar-keeps-right-webkit`, measured at eight widths.
- LIBTAB-014: `library-draws-one-add-chromium` and `library-draws-one-add-webkit`, in a real window, and `library-tabs.test.tsx`.
- LIBTAB-001 to LIBTAB-004: every reachable state, in `library-tabs.test.ts`.
- LIBTAB-003, LIBTAB-007, LIBTAB-009, LIBTAB-011, LIBTAB-012: a deleted chat, an archived one, a refused first message, focus, a split, the Recents row and an opening from elsewhere, in `library-tabs.test.tsx`.

## Cost

Opening, closing and finding an artifact's tab are O(t) for t open tabs. A tab
keeps ids and reading choices, never the artifact's bytes.
