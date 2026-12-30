# Projects: a project's page of tabs and its Chats tab

## User intent

In the Tasks layout a project is a page of tabs. The first tab is always the
project's lead, the chat with its coordinator, and it cannot be closed; a
New tab turns into Tasks, a task, a chat or a browser, each at most once per
subject; one click on the project brings back the tab last in front there, a
double click goes to the lead with the caret in its composer, and closing the
front tab hands the front to its right neighbour, else its left, else the
lead (project-tabs: `docs/state/services/desktop/workspace/project-tabs.md`).
The tab in front decides what a key does, so a key never acts for a tab that
is no longer in front, and a held close key closes one tab (project-tabs,
"Tab keys"). Every tab is one width, and closing one keeps the next close
button under the pointer (project-tabs, "Tab widths"). A browser tab reads
as its page's title; resting on one that is not in front shows a card with
the title, host and a picture of the page; a tab playing sound shows a
speaker (browser-tab-preview:
`docs/state/services/desktop/workspace/browser-tab-preview.md`). Opening a
second chat beside the drawn one keeps the tabs still while the drawn chat is
still on screen (project-tabs-split:
`docs/state/services/desktop/workspace/project-tabs-split.md`).

The Chats tab is how a person finds a project's chats again once their tab is
closed: a list with the coordinator on top and the rest grouped as Needs you,
Working and Earlier; a click peeks at a chat live over the list; opening one
takes the Chats tab's place so browsing never piles up tabs; a ⌘-click opens
it behind, just right of Chats; and the sort orders every group except
Working (project-chats: `docs/state/services/desktop/workspace/project-chats.md`).
The Issues view keeps no key hints (Saurav, 2026-12-01).

A draft and the coordinator chat start where the project runs, and an issue's
lead chat starts on the gateway that holds the issue (project-place-starts:
`docs/state/services/desktop/workspace/project-place-starts.md`).

## Requirements

- **PROJ-001**: A project opens on its lead, the chat with its coordinator; a project with only its coordinator shows no tabs, and once another tab opens the lead is the first tab and has no close. One click on the project brings back the tab last in front there, also after visiting another project, and a double click goes to the lead with the caret in its composer.
  Required scenarios: click-brings-back-the-last-front-tab, double-click-puts-the-caret-in-the-lead
  Tier: full
- **PROJ-002**: A New tab opens at the end of the row with the caret in its field; what is chosen in it (Tasks, Chats, a new chat, a browser, or a typed address) takes its place, and a kind already open is brought forward instead, so no tab is ever open twice.
  Required scenarios: new-tab-choice-takes-its-place, open-kind-is-brought-forward, typed-address-becomes-a-browser-tab
  Tier: full
- **PROJ-003**: A ⌘-click on a task opens it in a tab behind the front one; Back on a task page inside Tasks shows the list; and ⌘N in a project opens New task in its Tasks tab.
  Required scenarios: cmd-click-opens-a-task-behind, back-shows-the-tasks-list, cmd-n-opens-new-task
  Tier: full
- **PROJ-004**: Closing the front tab, by its close button or the close key for the surface, brings its neighbour forward with focus on that tab, never closes the lead or a pane under the page, and a held close key closes one tab; the address key selects a browser tab's address, also when its page is still loading as the key is pressed.
  Required scenarios: close-hands-the-front-to-the-neighbour, held-close-key-closes-one-tab, address-key-selects-the-browser-address
  Tier: full
- **PROJ-005**: Tabs share one width, and closing a tab never widens the rest under the pointer.
  Required scenarios: close-keeps-the-next-close-under-the-pointer
  Tier: full
- **PROJ-006**: A browser tab reads as its page's title; resting on one behind the front tab shows its card with title, host and a recent picture of that page, the front tab shows none, and closing the tab takes its card away; a tab whose page plays sound shows a speaker. While a card or the browser's More menu is over the front page, the page stays where it is: a full-size picture of it taken at that moment is drawn in its place before the native page is hidden, the card shows only then, and when the card goes the native page is shown again before the picture is removed ([browser page cover](../../../docs/state/services/desktop/workspace/browser-page-cover.md)).
  Required scenarios: background-tab-shows-its-card, front-tab-shows-no-card, playing-tab-shows-a-speaker
  Tier: full
- **PROJ-007**: In the Chats tab a click peeks at a chat live over the list with its composer and stepping moves the peek; opening it puts the chat in the Chats tab's place; and a ⌘-click opens it in a tab just right of Chats, behind it.
  Required scenarios: click-peeks-at-a-live-chat, open-takes-the-chats-tab-place, cmd-click-opens-behind-chats
  Tier: full
- **PROJ-008**: The Chats tab lists the project's chats under a plain Chats heading, the coordinator on top and the rest grouped as Needs you, Working and Earlier, and a sort by name orders Earlier while Working keeps the newest first.
  Required scenarios: chats-are-grouped-under-a-plain-heading, name-sort-orders-earlier
  Tier: full
- **PROJ-009**: A draft opened in a project moves with the project's home, keeping what was typed, and starts where the project now runs; an issue's lead chat starts on the gateway that holds the issue.
  Required scenarios: draft-follows-the-moved-home, issue-lead-starts-on-the-issue-gateway
  Tier: full
- **PROJ-010** [model]: In the model of one project's tabs, a second project that can go away, and the workspace bringing conversations forward, the front tab is always open, no tab is open twice, a drawn front tab shows its conversation, a deleted thread is never drawn, a task page lives only in Tasks, a double click lands on the lead, Back shows the list, a single click keeps the front tab, a ⌘-click opens behind, closing hands the front to the neighbour, and moving between places keeps a project's tabs.
  Model rules: desktop-workspace-project-tabs#FrontIsOpen, desktop-workspace-project-tabs#NoTwice, desktop-workspace-project-tabs#DrawnIsInFront, desktop-workspace-project-tabs#NoDeletedDrawn, desktop-workspace-project-tabs#PageInTasks, desktop-workspace-project-tabs#DoubleClickLead, desktop-workspace-project-tabs#BackShowsList, desktop-workspace-project-tabs#ClickKeeps, desktop-workspace-project-tabs#TaskTabBehind, desktop-workspace-project-tabs#CloseToNeighbour, desktop-workspace-project-tabs#OtherProjectKept
  Tier: pr
- **PROJ-011** [model]: In the model of a chat opened beside the drawn one, focus moving and panes closing, the drawn chat is always in a pane, choosing a tab puts its chat in the focused pane, and a move that keeps the drawn chat in a pane changes no tab and no project.
  Model rules: desktop-workspace-project-tabs-split#DrawnVisible, desktop-workspace-project-tabs-split#TabFocuses, desktop-workspace-project-tabs-split#StillBeside
  Tier: pr
- **PROJ-012** [model]: In the model of the Chats tab with a peek, the workspace bringing chats forward and a thread deleted, the front tab is open, no tab is open twice, a drawn front tab and a peek show their chat, opening leaves the list, a peek lives only on Chats, a deleted thread is neither drawn nor peeked at, opening a chat with no tab takes the Chats tab's place, and a ⌘-click opens just right of Chats, behind it.
  Model rules: desktop-workspace-project-chats#FrontIsOpen, desktop-workspace-project-chats#NoTwice, desktop-workspace-project-chats#DrawnIsInFront, desktop-workspace-project-chats#PickLeavesList, desktop-workspace-project-chats#PeekOnChats, desktop-workspace-project-chats#NoDeletedDrawn, desktop-workspace-project-chats#PickReplacesChats, desktop-workspace-project-chats#PickTabBehind
  Tier: pr
- **PROJ-013** [model]: In the model of a browser tab's card and picture, the card shows only behind the front tab, a closed tab is forgotten, and the picture is that page's latest.
  Model rules: desktop-workspace-browser-tab-preview#CardBehindFront, desktop-workspace-browser-tab-preview#ClosedForgotten, desktop-workspace-browser-tab-preview#PictureIsThePage, desktop-workspace-browser-tab-preview#LatestPicture
  Tier: pr
- **PROJ-014** [model]: In the model of the project's home moving and the coordinator chat beginning on different places, a draft is kept on the home last read, a chat started from a draft starts there, and a window that has read the chats shows a coordinator chat that began.
  Model rules: desktop-workspace-project-place-starts#DraftAtHome, desktop-workspace-project-place-starts#StartsAtHome, desktop-workspace-project-place-starts#ShownBegun
  Tier: pr
- **PROJ-015**: A tab dragged onto the pill at the strip's right end, or parked with ⌥⌘P, leaves the strip and stays on that project's pill; clicking it on the pill shows it in place, with no strip tab in front, until another place is chosen; while shown, the pill is only as wide as the tab's name needs, up to a limit past which the name is cut off (Saurav, 2026-12-25); dragging it onto the strip moves it back, a chat or terminal to its own project; a parked chat or terminal that ends leaves the pill (Saurav, 2026-12-17: "park the browser at the top", parked items per project) ([project tab places](../../../docs/state/services/desktop/workspace/project-tab-places.md)).
  Required scenarios: park-key-moves-the-tab-to-the-pill
  Check: `src/desktop/issues/adapters/store/places-parking.test.ts`.
  Tier: full
- **PROJ-016** [model]: In the model of two projects' strips, the parked items and the one shown, chats ending and one extra chat split into a layout, a tab is in at most one place, a project's front tab is its lead or in its strip, a parked item is shown only in the project it was parked from, the layout on screen belongs to the shown tab, and no layout, strip or parked item holds a chat that ended.
  Model rules: desktop-workspace-project-tab-places#OneHome, desktop-workspace-project-tab-places#FrontExists, desktop-workspace-project-tab-places#ShownScoped, desktop-workspace-project-tab-places#LiveIsShown, desktop-workspace-project-tab-places#ViewAlive, desktop-workspace-project-tab-places#ParkingAlive
  Tier: pr
- **PROJ-017**: The sidebar lists only pinned projects, and the shown one; until a person pins or unpins one, the first four are pinned, and a project the person makes is pinned. Projects, at the top of the sidebar, lists every project as a folder tinted by its icon's colour, and the folder's right-click menu (and the sidebar row's) pins the project to the sidebar or unpins it; the folder itself carries no pin button (Saurav, 2026-12-18).
  Required scenarios: unpin-and-pin-from-projects
  Check: `src/desktop/issues/model/pinned-projects.test.ts`.
  Tier: full
- **PROJ-018**: A project's icon is a picture the gateway finds inside the project's folder and resources: an app icon, then a site icon, then a logo, ranked by name and size, never through a link that leads outside them and never a picture over 1 MiB; the window shows it fitted to 128 px, and a project with none shows its initial (Saurav, 2026-12-18: icons are found server side).
  Required scenarios: icon-from-the-project-folder
  Check: `cargo test -p nessa-conversation --lib project_icon` (ranking), `cargo test -p nessa-conversation-stores --lib project_icons` (`reads_only_inside_the_root`), `cargo test -p nessa-gateway --lib icon_tests`.
  Tier: full
- **PROJ-019**: Right-clicking a Recents row offers Close tab; a row that holds one chat also offers that chat's own menu, and its Delete, once confirmed, deletes the chat and the row leaves Recents (Saurav, 2026-12-18: "right click … ability to delete … chats").
  Required scenarios: recents-row-menu-deletes-the-chat
  Tier: full
- **PROJ-020**: Wherever a row of tabs is drawn, in a project or in Recents, ⌘1 to ⌘9 (Control elsewhere) go to the tab in that place, counted from the left with the home tab first; parked tabs are not counted, 9 is the ninth tab and not the last, and a number with no tab does nothing. It works with the caret in the message box or a terminal and, on a Mac, with the keyboard inside a web page. Where no tabs are drawn, ⌘1 to ⌘4 go to that pane as before (Saurav, 2026-12-25: "whenever i am in this view weather its project or recent command 1 should take me. to first tab commnd 2 to second and so on until 9th").
  Required scenarios: number-key-picks-the-tab-in-that-place
  Check: `src/desktop/issues/ui/project-terminal-tabs.test.tsx`, `src/desktop/issues/ui/tab-keys.test.ts`, `src-tauri/src/app_menu.rs`.
  Tier: full
- **PROJ-021**: A tab looks the same in the row above the page and in Recents: as tall, with the same corners, and its icon and name as far from its left edge. The right panel's tabs share the height, corners, close button and the icon's distance, and at rest show a name that fits whole. The stacked icon of a Recents row that holds several tabs leaves the names of all rows on one line and does not touch its own. Its close button is a rounded square as far from the tab's top and bottom as from its right edge, its corners following the tab's, and is drawn over nothing. A name too long for the room fades out before the button and never ends in dots (Saurav, 2026-12-28: "the cross button is not fully occupying everything … make out tabs look like this please", "would be nice to have a consistent UI").
  Required scenarios: tab-and-recents-row-share-their-measures, tab-and-recents-row-share-their-measures-webkit
  Check: the stacked icon by the visual coherence review.
  Tier: full
- **PROJ-022**: The pages of Nessa's own that open as tabs (the Library, Tasks, Chats, Artifacts, Handoffs and History), and a web page with no icon of its own, have an icon on a solid tile, like a New tab's, wherever a tab is drawn. In a stack of icons each one stands on a solid tile, a site's icon and a task's ring too, so none shows the one behind it (Saurav, 2026-12-29: "on that tab the icon is transparent in history have proper tab").
  Required scenarios: stacked-icons-are-solid-chromium, stacked-icons-are-solid-webkit
  Tier: full
- **PROJ-023**: The tabs open in projects, Recents, the Library and apps are there again after Nessa quits or updates, in the same order, with each place's own tab in front, parked tabs on their pill and pinned rows pinned (Saurav, 2026-12-30: "Yes, bring all tabs back"). Nessa opens on Tasks as before, and a page loads only when its tab is opened. A private page is never written down. A terminal, a New tab and an empty browser end with the app, and so does which tabs stood side by side. A chat's tab, and every tab in a project, shows again once that chat or project is listed, in the spot it had, and never opens by itself or takes the front from what the person chose meanwhile. Damaged or missing storage gives no tabs, never a window that fails.
  Required scenarios: tabs-come-back-after-a-restart
  Check: `src/desktop/issues/model/kept-tabs.test.ts`, `src/desktop/issues/adapters/store/kept-tabs.test.ts`, `src/desktop/browser/browser-view.test.tsx` (a private page never gives its address away).
  Tier: full

### Which tabs come back

| Tab or place when Nessa closed | At the next start |
| --- | --- |
| A web page in Recents, the Library or an app | back at once, not loaded |
| A private page | gone, and never stored, also not while it stops being private |
| An artifact, a list, a task or an app's page there | back at once |
| Tasks, a task, Chats and the like in a project | back once the project is listed |
| A chat, or a page forwarded for a chat | back once the chat is listed |
| A chat that was not sent yet | back with its words, once its [kept draft](../desktop/composer-draft-keep.md) is read; without words it waits like a chat that is not listed |
| Either of these, not listed (deleted, archived, or its computer is off) | not shown, and still kept, at most 200 of them |
| A terminal, a New tab, an empty browser | gone |
| A tab closed before | gone |

"Not listed" is never read as "deleted": the first list of chats can be a part
of it, and a computer that is off lists nothing. So a tab waits instead
(`model/waiting-tabs.ts`), and nothing is dropped for a slow or failed answer.

A tab that arrives moves nothing the person sees: not the focus, not the view,
and not the front of a place that was opened since the start. A row on screen
that was emptied stays empty until it is left. Clear and closing a place end
the wait of what is kept there, and a pinned row stays pinned while it waits.

## Chaos envelope

Quiet. Nothing on a project's page waits on the gateway, so no answer can
come back late (project-tabs, project-chats). PROJ-009 needs two gateways
(the Mac and a box) and holds under a gateway restart between the home's
read and the draft's first message (project-place-starts). Nightly for that
fault.

## Old checks mapped

| Old file | Outcome it asserted | Replaced by | Needs |
|---|---|---|---|
| stress-steps/projectTabs.mjs | a click opens the lead tab; another project and back keeps the front tab; a double click puts the caret in the lead's composer | PROJ-001 click-brings-back-the-last-front-tab, double-click-puts-the-caret-in-the-lead | window |
| stress-steps/projectTabs.mjs | a New tab's Tasks tile opens Tasks; New chat and Browser open their tabs; an address typed in a New tab turns it into a browser tab in place; ⌘T opens a New tab with the caret in its field and no focus ring | PROJ-002 new-tab-choice-takes-its-place, typed-address-becomes-a-browser-tab (the focus ring is mock parity) | window |
| stress-steps/projectTabs.mjs | a ⌘-clicked row opens a task tab behind; it shows the task and Back the Tasks tab; ⌘N opens New task | PROJ-003 cmd-click-opens-a-task-behind, back-shows-the-tasks-list, cmd-n-opens-new-task | window |
| stress-steps/projectTabs.mjs | closing a tab shows its neighbour; ⌘W in the app window, ⌥⌘W and ⇧⌘W in a browser close the front tab and leave focus on a tab, never the lead, never a pane under it, never on a held repeat; ⌘L selects a browser's address | PROJ-004 close-hands-the-front-to-the-neighbour, held-close-key-closes-one-tab, address-key-selects-the-browser-address (surface and chord are generator parameters) | window |
| stress-steps/projectTabs.mjs | tabs share one width and closing one never widens the rest | PROJ-005 close-keeps-the-next-close-under-the-pointer | window |
| stress-steps/projectTabs.mjs | a browser tab reads as its page's title; resting on a tab behind opens its card after a delay with title, host and picture; the front tab opens none; a page playing sound puts a speaker on its tab; a page that moved while hidden drops its old picture; closing takes the card away | PROJ-006 background-tab-shows-its-card, front-tab-shows-no-card, playing-tab-shows-a-speaker (the latest picture is PROJ-013) | window |
| stress-steps/projectTabs.mjs | a board column holds its cards and a click opens one | IBOARD-002 (issue-board.md) | window |
| stress-steps/projectTabs.mjs | a lead reads as its thread's name, never its brief | ILEAD-001 lead-thread-is-named-after-the-issue (issue-leads.md) | agent turn |
| stress-steps/projectChats.mjs | + Chats lists the project's chats under a heading with no count; Name, A to Z sorts Earlier | PROJ-008 chats-are-grouped-under-a-plain-heading, name-sort-orders-earlier | window |
| stress-steps/projectChats.mjs | a click peeks at a chat over the list with a composer and J steps the peek; Escape closes it | PROJ-007 click-peeks-at-a-live-chat | window |
| stress-steps/projectChats.mjs | Open as a tab puts the chat in the Chats tab's place; a ⌘-click opens a tab right of Chats behind it | PROJ-007 open-takes-the-chats-tab-place, cmd-click-opens-behind-chats | window |
| stress-steps/issueSidebar.mjs | going back to the project shows the tab it left in front | PROJ-001 click-brings-back-the-last-front-tab | window |
| issues-board.mjs project | a project row opens its page on the lead tab; a New tab's Tasks opens that project's Tasks tab | PROJ-001 click-brings-back-the-last-front-tab, PROJ-002 new-tab-choice-takes-its-place | window |

## Assumptions for Saurav

- The Chats heading shows no count (old projectChats check). project-chats
  describes the header without a count, and the 2026-12-01 decision removes
  key hints and empty-state subtext, but no source says "no count". Keep it
  in PROJ-008?
- The tab strip names no project (old projectChats header comment). No
  source states it. Rule or mock parity?
