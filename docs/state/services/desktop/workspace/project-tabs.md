---
id: desktop-workspace-project-tabs
title: Keep each project's tabs in the Tasks layout
kind: statechart
status: implemented
parent: desktop-workspace
summary: A project in the Tasks layout opens on its lead's chat and keeps a row
  of tabs (Tasks, a task, a chat, a browser). The places slice owns every
  project's tabs; the workspace's focused pane owns which conversation is drawn;
  the root reducer keeps the two in step inside one reduction.
sources:
  - docs/state/tla/services/desktop/workspace/ProjectTabs.tla
  - src/desktop/issues/model/project-tabs.ts
  - src/desktop/issues/model/kept-tabs.ts
  - src/desktop/issues/model/waiting-tabs.ts
  - src/desktop/issues/adapters/storage/kept-tabs.ts
  - src/desktop/issues/model/space.ts
  - src/desktop/issues/model/app-places.ts
  - src/desktop/issues/adapters/store/app-tabs-commands.ts
  - src/desktop/issues/ui/app-homes.tsx
  - src/desktop/issues/adapters/store/places-slice.ts
  - src/desktop/issues/adapters/store/project-tabs-root.ts
  - src/desktop/issues/adapters/store/project-tabs-commands.ts
  - src/desktop/issues/ui/project-page.tsx
  - src/desktop/issues/ui/tab-strip.tsx
  - src/desktop/issues/ui/tab-list.tsx
  - src/desktop/issues/ui/tab-button.tsx
  - src/desktop/issues/ui/tab-keys.ts
  - src/desktop/issues/ui/keep-focus.ts
  - src/desktop/browser/page-keyboard.ts
  - src/desktop/issues/ui/new-tab.tsx
  - src/desktop/issues/ui/library-new-tab.tsx
  - src/desktop/issues/ui/home-tab.tsx
  - src/desktop/issues/ui/artifact-tab.tsx
  - src/desktop/issues/ui/chat-bubble.tsx
  - src/desktop/issues/model/new-tab.ts
  - src/desktop/issues/model/tab-width.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ProjectTabs.tla
  config: tla/services/desktop/workspace/ProjectTabs.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-01T05:53:48.427Z
  config: tla/services/desktop/workspace/ProjectTabs.cfg
  modelDigest: eca5bcce4d13e62fd62f4dc55e16eacd9022312f1ae523b0dd52e9a309ae78b6
  states: 1218
  held:
    - TypeOK
    - FrontIsOpen
    - NoTwice
    - DrawnIsInFront
    - NoDeletedDrawn
    - PageInTasks
    - DoubleClickLead
    - BackShowsList
    - ClickKeeps
    - TaskTabBehind
    - CloseToNeighbour
    - OtherProjectKept
  broke: []
  unchecked: []
---
# Keep each project's tabs in the Tasks layout

In the Tasks layout a project is a page of tabs. The first tab is always the
project's **lead**: the chat with its coordinator. It cannot be closed. The
+ button opens a New tab, which turns into the other kinds, each at most once per subject:

- **Tasks**, the project's list or board, with a task page held inside it.
- **A task**, opened with Command-click on a task anywhere (a list row, a
  sub-task row, a board card, the "part of" link). It opens behind the tab in
  front.
- **A chat**, a new chat in the project, or a thread the workspace brings
  forward.
- **A browser**, drawn by the window's native browser view inside a pane, so
  it can stand in a split ([pages in a split](project-tabs-split.md#browser-pages-in-a-split)).
- **Artifacts**, the project's published files, the
  [Library](library-feed.md)'s list for this project alone.
- **A New tab**, which becomes whichever of these is chosen in it.

One click on a project in the sidebar brings back the tab that was last in
front there. A double click always goes to the lead with the caret in its
composer. Closing the front tab hands the front to its right neighbour, else
its left, else the lead.

## Spaces

A project is one kind of **Space**: a home with tabs beside it. The others are
the loose tabs under Recents (no home), the Library and an app. All four keep
their tabs in the same slice and change them with the same functions.
`model/space.ts` is the one table of what each Space's home is and which kinds
of tab may open in it, and the slice asks it on every step that adds a tab. A
step it refuses changes nothing. The one exception is a page a person puts in
a split, which follows its pane. An app opens nothing until it
has an answer, which the slice keeps in `apps`.

Projects, loose tabs, the Library and apps show this way. An app's home is its own page,
drawn by `ui/app-homes.tsx` over the project page and kept mounted while a tab
is in front, so the app is never loaded again. An app asks for a tab through
its page's bridge, and `appTabOpened` puts it in the app's Space once
`appOpeningsAnswered` has kept the gateway's answer ([an app's tabs](../../../../../design/features/desktop/app-tabs.md)).
`appClosed` takes the Space away when the app is removed, or is unpinned with
no tabs left.

An app's page can be a tab as well (`kind: "view"`): one the app asked for in its
own Space, or one the person added to a project from its New tab. `AppHomes`
draws those over the project page too, one frame for each tab's id, for as long
as a tab with that id is open or parked (`selectAppTabs`).

An app that keeps chats is shown in place of the project made for it. The
installed list says which project that is, `appsListed` keeps it in
`appProjects`, and `adapters/store/project-tabs-root.ts` turns every step that
names that project into the same step in the app's Space. Its tabs and parked
tabs move there once, when the window first learns it. The rules are in
[Spaces](../../../../../design/features/issues/spaces.md).

## The Library's tabs

The Library's home is its page. An artifact opened there is a tab, one for each
artifact, and web pages and chats stand beside it. An artifact's chat is drawn
by the workspace's panes in a column beside the artifact, so while it shows,
the focused pane holds it. The rules are LIBTAB-001 to LIBTAB-012 in
[Library tabs](../../../../../design/features/desktop/library-tabs.md).

```mermaid
stateDiagram-v2
    [*] --> Alone: opened from the Library
    Alone --> Beside: Show chat, its chat exists
    Alone --> Fresh: Show chat, its chat was deleted
    Beside --> Alone: Hide chat
    Fresh --> Alone: Hide chat
    Beside --> Alone: that chat is deleted
    Fresh --> Alone: that chat is deleted
    Alone --> Gone: the artifact is deleted
    Beside --> Gone: the artifact is deleted
    Fresh --> Gone: the artifact is deleted
    Gone --> [*]: close
```

- **Fresh** is a new chat whose first message carries the artifact. The draft
  holds that artifact until the message is sent.
- When the window does not list the chat, it asks the chat's computer whether
  the chat was deleted. Until it says so the bubble is off and no new chat
  starts, since the chat may only be archived.
- A chat leaving the list makes the open tab read its artifact again, because
  the gateway sends no change for a chat it no longer has.

## Who owns what

| Fact | Owner | How the page reads it |
| --- | --- | --- |
| Which place shows (all tasks, a task page, a project, the panes) | Issues places slice (`shown`) | `selectIssuesShown` |
| What a Space's home is, and what may open in it | `model/space.ts`; for an app, the last answer in the places slice (`apps`) | `homeOf`, `mayOpen` |
| Which project is an app's own | the gateway's installed list, held in the places slice (`appProjects`) | `selectAppProjects`, `placeOfProject` |
| Each project's tabs and its front tab | Issues places slice (`projects`), changed only by `model/project-tabs.ts` | `selectProjectTabs` |
| Which kept tabs still wait for their chat or project | Issues places slice (`waiting`), let in by the root reducer after it settled the action, so an arriving tab moves no pane | `waitingLetIn` |
| Which tabs were open when Nessa closed | the window's storage, read once at the start and written from the places slice (`adapters/storage/kept-tabs.ts`) | `issuesOpenedWith` |
| Whether the New task dialog is open | Issues places slice (`creating`) | `selectCreating` |
| Which conversation is drawn in the panes | the workspace's focused pane | `selectInFront` |
| A tab's label (task title and status, chat title) | the Issues copies and the session summaries | `useTabLabel` |

The tabs never keep a copy of a title or a status. A chat tab holds only its
session id; a task tab only its issue id.

## After Nessa starts again

The window keeps the open tabs in its own storage and the slice starts from
them, so there is one owner while the app runs: the slice. `model/kept-tabs.ts`
is the one place that says which tabs are written and what is read back. It
writes what names a tab (a page's address and title, a chat's id), never what
another owner knows, and never a private page.

```mermaid
sequenceDiagram
    participant D as Window storage
    participant S as Places slice
    participant G as Computers
    D->>S: tabs of the last run, before the first drawing
    Note over S: Tasks is shown, no page is loaded.<br/>Tabs that need a chat or a project wait, unseen
    G-->>S: projects and chats, in parts, computer by computer
    Note over S: each waiting tab takes its spot<br/>once its chat or project is listed
    S->>D: every change of the open tabs, the waiting ones too
```

```mermaid
stateDiagram-v2
    [*] --> Waiting: kept, and needs a chat or a project
    [*] --> Open: kept, and needs neither
    Waiting --> Open: listed, and its row is not on screen without a tab
    Waiting --> [*]: its place is closed, or the chat is open already
    Waiting --> Waiting: quit and start again (at most 200)
    Open --> [*]: closed
```

A tab that is not listed is not taken as deleted: the first chat list can be a
part, a read of the projects can fail, and a computer can be off. Waiting costs
one look per waiting tab when the lists or the places change, and nothing once
none waits. A place that was opened keeps the front the person left it with. A
draft kept on this device counts as a listed chat.

A browser view is private or normal for its whole life. Turning Private off ends
the view and starts an empty normal one (`BrowserView`), and the address is
cleared before the tab is marked normal, so a private address never belongs to a
page that is written down, also when the page was still opening or failed.

A page that came back is a page out of sight that was never opened, which
`BrowserView` draws nothing for, so memory and the network are used only from the click on.
Which rules hold is PROJ-023 in
[project places](../../../../../design/features/issues/project-places.md).

## States and events

```mermaid
stateDiagram-v2
    [*] --> All
    All --> Project: click a project (front tab kept)
    All --> Project: double click (lead in front)
    Project --> All: the Tasks row
    Project --> Project: select, add, close a tab
    Project --> Panes: a conversation outside any project comes forward
    Panes --> Project: click a project
    state Project {
        [*] --> Lead
        Lead --> Tasks: New tab's Tasks, Command-N
        Tasks --> TaskPage: click a task
        TaskPage --> Tasks: Back
        Tasks --> TaskTab: select a task tab
        TaskTab --> Tasks: Back
        Lead --> Chat: New tab's New chat, a thread comes forward
        Chat --> Lead: close (no neighbour)
    }
```

- **Tabs that draw panes.** The lead, a chat, a terminal and a browser tab
  draw the workspace's panes. Moving to one of them opens its conversation in the
  focused pane in the same reduction (`channelOpened` for the lead, with the
  draft id minted by the command; `openSession` or `draftCreated` for a
  chat). A browser tab puts its page there. A task and Tasks leave the pane
  alone.
- **Following the workspace.** When something else brings a conversation
  forward (Open thread on a task, the switcher, a card in a chat, an agent),
  the reducer finds its project and opens its lead or its chat tab. A pane
  the workspace moves by itself is followed only while a conversation is
  drawn; behind Tasks, a task or a browser the tabs stay as they are. While
  the drawn conversation is still in any pane (a chat opened beside it, or
  focus moved to the pane beside), nothing is followed:
  [project-tabs-split](project-tabs-split.md).
- **Gone.** A deleted session's chat tab closes as if closed by hand, and a
  project that goes away drops its tabs. A chat not sent yet keeps its tab
  when the workspace lets go of its empty draft; choosing the tab opens an
  empty chat under the same id again.
- **Command-N.** In this layout it asks for a new task: in a project it
  opens or selects the Tasks tab (the same as choosing Tasks in a New tab) and the dialog
  opens there.

Nothing here waits on the gateway, so no answer can come back late. Every
move is a synchronous change of the store, and the one async source, the
workspace's own pane changes, is read after each reduction rather than
remembered.

## New tab

+ and Command-T open a **New tab** at the end of the row and bring it to the
front, with the caret in its field. The field draws no focus ring as it
opens (`--nessa-search-focus-outline-width: 0`): the caret and its focus
fill already say where typing goes. The field reads what is typed: an address
offers "Open" that site, anything else lists the project's matching chats
and a web search. Below it, tiles open Tasks, Chats, Artifacts, a new chat or
an empty browser. What is chosen takes the New tab's place in the row
(`fromNewTab`); a kind that is already open (Tasks, Chats, Artifacts, a chat that has
its tab, the lead) is selected instead and the New tab closes. A new chat
closes the New tab and opens the way a new chat always does. What is typed
belongs to that New tab in the model (`typeInNewTab`), so switching away and
back keeps it.

```mermaid
stateDiagram-v2
    [*] --> NewTab: + or Command-T
    NewTab --> Browser: Enter on an address or a search (in place)
    NewTab --> Tasks: Tasks tile (in place, or select the open one)
    NewTab --> Chats: Chats tile (in place, or select the open one)
    NewTab --> Artifacts: Artifacts tile (in place, or select the open one)
    NewTab --> Chat: a chat row (in place, or select its tab)
    NewTab --> Lead: the lead's chat row
    NewTab --> [*]: close, or New chat
```

`new-tab.test.ts` runs every choice from every starting row: no New tab is
left, no tab is open twice, the chosen tab is in front and sits where the New
tab was. The random runs in `project-tabs-root.test.ts` mix New tab moves
with every other move.

## Tasks lists' top row

Every Tasks list (every project's, a project's Tasks tab, and a shared
project's) starts with its tabs row: Active, Backlog, Done and All, then
Search and, where the project keeps its own tasks, New task. Every-project
Tasks draws no title above the row, because the sidebar row that opens it is
already named Tasks; the page keeps "Tasks" (or "Tasks on" a computer, with a
computer filter on) as its region name.

Search in every Tasks list draws no focus ring
(`--nessa-search-focus-outline-width: 0` on `.issues-search`). The kit keeps
that variable for a field that takes focus as its page opens; these fields do
not, but the ring was the only bordered thing on the row and read as an
error state, so the decision was to drop it on every Tasks list alike. The
field's focus fill and caret still say where typing goes, and the `/` key
still focuses it.

## Tab keys

Each tab type declares its own chords in one table
(`src/desktop/issues/ui/tab-keys.ts`), and the page declares the chords that
hold on every tab. The tab in front decides: its own chord wins, then a page
chord it does not take. The keys hold no state of their own. They read the
front tab the places slice already owns, so a key can never act for a tab
that is no longer in front.

| Chord | Lead | Tasks, a task, Chats, a chat | Browser | New tab |
| --- | --- | --- | --- | --- |
| Command-T | New tab (page) | New tab (page) | New tab (page) | New tab (page) |
| Command-1 to Command-9 | the tab in that place (page) | the tab in that place (page) | the tab in that place (page) | the tab in that place (page) |
| Command-L | left alone | left alone | address bar, selected | its field, selected |
| Command-W (app window) | the window's: close the pane | close the focused pane of a split, else the tab | close the focused pane of a split, else the tab | close the tab |
| Option-Command-W, Shift-Command-W (browser) | nothing | close the tab | close the tab | close the tab |

While the tab in front is split, Command-W closes the focused pane and nothing
else, whatever the pane shows; a page's pane takes its page with it. The tab
stays with what is left ([project-tabs-split](project-tabs-split.md)).
Option-Command-P parks the focused pane in the same way. Otherwise closing with a key
closes the tab in front, so its neighbour comes forward
(`CloseToNeighbour`). Unlike the ×, it does not start a width hold of its own (that hold only keeps the next × under a pointer); a hold an earlier × started still applies. When the close takes focus away with it, focus moves to the tab that came
forward. The tab in front is read
from the store as the key arrives, never from the last render. The lead has
no close, so a fresh Command-W on it goes on to the window's own (close the
focused pane). Off a Mac, a chord pressed with AltGr in a text field is left to the field,
because AltGr (Ctrl+Alt on many layouts) may type a character there; in a browser that means the New tab field's own Ctrl+Alt+W types instead of closing, and its × still closes it. A held key's repeats close nothing: holding Command-W closes
one tab, and can never run on into the lead and close its pane. In a browser
tab (the web window) Chrome and Safari keep Command-W and Shift-Command-W for
their own tab and window and never hand them to the page, except in an
installed app window, which hands it Shift-Command-W. So there the page
closes a tab with Option-Command-W, and takes Shift-Command-W for an
installed app window; the × tooltip names the first.

Command-1 to Command-9 count the row as it is drawn (`stripIds`): the home tab
first, then each tab, without the parked ones. Nine is the ninth tab, not the
last, and a number past the last tab does nothing. When no row is drawn (a
project with only its lead, or a single tab in Recents), the page leaves the
chord alone and Command-1 to Command-4 stay the window's pane keys. The caret
goes to the chat or terminal that comes forward; if any other tab takes the
focused element away, focus goes to that tab. The number of the chat or
terminal already in front brings the caret back to it. A shared project's row
(`shared-project.tsx`) answers the same keys.

Command-W and Command-1 to Command-4 are the chords a tab takes over from the
window (`takesOver`).
The page's keys listen as the event comes down (`useKeyBindings`' `over`),
so they hear it before the window's whatever the mounting order; a key the
page acts on is marked taken and the window's keys leave it. While the page
sits under a cover or a modal dialog is open, its keys act on nothing and the
window's keys get the event as if the page had none. Covered means what the
window's own keys go by too: the page inert, a modal dialog, the window's
keys suspended (`selectWorkspaceKeysSuspended`) or a widget over the panes
(`selectWindowWidget`), whose Command-W the window keeps; a matched key's native
default is still prevented, the same rule as the window's own keys
(`docs/design/workspace-shortcuts.md`). Apart from what `takesOver` names, no
tab chord may be one the window already binds. `tab-keys.test.ts` checks every
tab type against every chord on a Mac and elsewhere, in the app window and a
browser: one answer at most, the front tab's own first, and only Command-W and
Command-1 to Command-4 overlap `workspaceShortcuts` (its `closePane` and
`focusPane1` to `focusPane4`). `key-bindings.test.ts`
checks that a page that takes a chord hides it from the window's keys, a page
that answers nothing does not, and a page key that throws still keeps it. The stress step
`projectTabs` presses the surface's close chords on New tabs: the tab goes,
its neighbour comes forward with focus on its tab, nothing opens in its place,
no pane under the page closes, and a repeat closes nothing, on the lead too.

When the caret is inside the web page a browser tab draws, that native view
gets the key first, as it does for every window key. On a Mac the app menu
(`src-tauri/src/app_menu.rs`) holds Command-T, Command-L, Command-W and
Command-1 to Command-9 and passes the key on, because the default menu would
close the whole window on Command-W and the page would swallow the rest. The
first three give the keyboard back to Nessa's page at once. A number leaves it
in the web page until something else is in front or the caret goes to a chat
(`src/desktop/browser/page-keyboard.ts`), so a number with no tab, or the
page's own, never interrupts typing there. Windows and Linux have no such menu, so there these keys work once
Nessa's own page has the keyboard.

## Tab widths

Every tab, the lead's too, is one width: the strip's room shared out,
never wider than 200px or narrower than 104px; past that the row scrolls and
the front tab is kept in view. The tab strip owns one more fact, the width
held since the last close (`model/tab-width.ts`). Closing a tab in the
middle holds the width the tabs had, so the next tab slides under the
pointer. Closing the rightmost tab holds a width that ends the strip where it
ended, so the next close button lands under the pointer. Opening tabs can
still shrink them; once one tab is left beside the lead, nothing is held.
Width changes ease over 180ms and a New tab grows in from nothing, with no
motion when Motion is reduced. `tab-width.test.ts` runs every run of closes
from either end.

A browser tab shows its site's icon once the page has one (the native view
reads it, `favicon-cache.ts` keeps it per site), else the globe.

## Scale

Tabs are kept per project in a record keyed by project id, so a window with
many projects touches only the shown project's tabs. A tab strip draws the
tabs the person opened, not the project's tasks or threads.

## Bounded rule model

The model follows one project in full (Tasks with a page held inside it, one
task tab, one chat tab for a thread), a second project open on its lead that
can go away, every-project Tasks, and a terminal or widget coming forward. For the tabs the
plain panes are a place outside every project like every-project Tasks, so one
place stands for both. It checks that the front tab is always open
(`FrontIsOpen`), that no tab is open twice (`NoTwice`), that a project page
whose front tab is a conversation shows that conversation in the workspace
(`DrawnIsInFront`), that a deleted thread is never drawn (`NoDeletedDrawn`),
that a task page is held only inside an open Tasks tab (`PageInTasks`), that
a double click lands on the lead (`DoubleClickLead`), and that Back shows the
list (`BackShowsList`). Four rules are about a single step, so every step records
each in a flag of its own and the checker reads the flag as an invariant: a
single click keeps the front tab (`ClickKeeps`), Command-click opens behind
(`TaskTabBehind`), closing the front tab hands it to the neighbour
(`CloseToNeighbour`), and moving between other places keeps a project's tabs
(`OtherProjectKept`).

A browser tab moves like a task tab, so the model leaves it out. Every
modelled project has a lead; a project whose coordinator is off draws, behind
its lead tab, whichever of its chats the workspace opens, and the reducer's
random runs check that this never piles up drafts. Command-N in
a project opens or selects Tasks. Tab labels, drawing and keyboard focus are left
out. The negative controls are in
[project-tabs.mjs](../../../../../scripts/state-docs/probes/project-tabs.mjs).

## Model coverage

Disposition: direct model. The bounded rule model section names the modeled
owner slice and finite abstraction.

Excluded: All exclusions stated in the owning Bounded rule model section
remain outside verification.

Source review scope: the project tabs as built. A model result establishes
bounded design safety only. The reducer's transitions are replayed against
random event runs in `project-tabs-root.test.ts`, and the window is checked by
the conversation stress suite's `projectTabs` step.
