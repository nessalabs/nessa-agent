# Feature: What the desktop's browser has open, seen from elsewhere

## User intent

Saurav, 2026-12-28, on the iPhone app: "also show artifacts and other tabs", "we
need to build those and show those nicely as well". The phone's Browser tab shows
a project's open pages and what was visited, as the desktop does. Only the
desktop's window knows its tabs and only its browser its history.

The primitive is what the desktop says of its browser, kept while it is there to
say it, as [the window it shows](desk-area.md) is.

## Requirements

- **BROWSERPAGES-001**: A project's list has its open tabs first and then the visited pages, each the latest first. A page that is open here is not listed again as visited.
  Required scenarios: open-tabs-first
- **BROWSERPAGES-002**: Each telling replaces what the same window told before, also over an older connection, and all of it goes with the connection.
  Required scenarios: told-again-and-gone-with-its-connection, a-window-that-connected-again
- **BROWSERPAGES-003**: A person's pages are listed for that person only, and only in a project they may read.
  Required scenarios: another-person, a-project-the-caller-may-not-see
- **BROWSERPAGES-004**: A list has at most 200 pages and fits one message, and says when pages were left out here or before they were told. What is not a page is refused and replaces nothing.
  Required scenarios: more-than-fits, what-is-not-a-page
- **BROWSERPAGES-005**: The desktop tells every page a project of its own gateway has open in its own tabs, drawn or parked. A page beside a chat is the chat's and is not told. It never tells a private page, a page of no project, or a page of another gateway's project.
  Required scenarios: open-and-parked, never-told, listed-elsewhere-while-the-window-is-open
- **BROWSERPAGES-006**: Only web pages are told, none whose address carries a password, each address once with its latest visit, and never more than one message holds. A tab older than the known history counts as visited no later than it.
  Required scenarios: latest-visit, only-pages, fits-one-message, restored-tab
- **BROWSERPAGES-007**: Many changes at once are told once, no change is told twice to one connection, and a new connection is told again. While only titles change, telling waits longer; a page that comes or goes never does. A history that can't be read keeps the one read before.
  Required scenarios: once-for-many-changes, history-changed, connected-again, once-after-a-failure, while-connecting, no-connection, only-titles, moved-between-projects, cleared-after-a-title, history-unread

## Plan

`browser_pages.rs` in `nessa-gateway-desk` answers `window.publishBrowserPages` and
`browserPages.list`. What is told is held in memory for each connection and never
stored: the browser keeps its history, and a second copy would outlive a visit the
person removed. The port `SeesProjects` asks whether a project may be read, which
`nessa-server/src/composition/desk_area.rs` answers from the chats' Cedar rule.

On the desktop, `issues/model/open-pages.ts` finds the tabs and
`browser/model/told-pages.ts` decides what is told; both do no I/O.
`browser/page-teller.ts` reads the newest page of
history 0.4 seconds after a change and sends what is new, after 10 seconds when only
titles are. Sending the latest value, trying again and telling a new
connection is `workspace/adapters/gateway/latest-sender.ts`, which the window's own
publisher uses too.

The browser has one history for all projects, so every project lists the same
visits. Listing sorts at most 200 tabs and 200 visits for each window.

## Verification

- BROWSERPAGES-001 to 004: `crates/nessa-gateway-desk/tests/browser_pages.rs`.
- BROWSERPAGES-005: `src/desktop/issues/model/open-pages.test.ts`.
- BROWSERPAGES-005 from a real window to another device: `verification/eval/desktop/stories/pages-told-to-other-devices.ts`.
- BROWSERPAGES-006: `src/desktop/browser/model/told-pages.test.ts`.
- BROWSERPAGES-007: `src/desktop/browser/page-teller.test.ts`.
