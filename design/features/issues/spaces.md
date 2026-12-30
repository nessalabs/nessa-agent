# Spaces: one tab model for projects, the Library and apps

## User intent

Projects, the Library and apps work the same way: a home page, with tabs
beside it for whatever is opened (Saurav, 2026-12-22: projects, Library and
apps are one primitive; refactor the shared code rather than build it twice).
In the code such a place is a **Space**. People still see the project's name,
Library and the app's name.

A Space says two things, and the tab model does the rest:

| Space | Home | What may open in it |
| --- | --- | --- |
| Project | its lead chat | everything |
| Loose tabs under Recents | none | everything but the Artifacts list, which goes to the Library |
| Library | the Library page | artifacts, web pages and their history, chats |
| App that keeps chats | the app itself | the person opens everything but tasks; the app, only what the policy engine allowed it |
| Any other app | the app itself | only what the policy engine allowed that app |

Opening, closing, moving, parking and remembering tabs is one set of
functions for all four (`src/desktop/issues/model/project-tabs.ts`), and
which place may do what is one table (`src/desktop/issues/model/space.ts`).

Projects, loose tabs, the Library ([its tabs](../desktop/library-tabs.md)) and
apps ([their tabs](../desktop/app-tabs.md)) show this way.

### An app that keeps chats

An app has one entry in the sidebar, and everything of it happens inside
(Saurav, 2026-12-26: "Nothing should flow in Nessa"). An app that starts chats
needs a place to show them, so its place works like a project: its page is the
first tab and can't be closed, and a New tab beside it opens the app's chats, a
new chat, artifacts, a terminal or a web page. An app that starts no chats is
just its page, with no row of tabs until it opens one itself.

The gateway says which apps keep chats (`keepsSessions` on an installed app): the
ones whose package asks to start or change chats. It also says which project
was made for the app. The window shows that project only as the app: it is not
in the sidebar's projects or on the Projects page, and whatever asks for it (a
chat's address, a notice, a row in Needs you) opens the app's place. The
project itself stays what it was in the gateway; only where it shows changes.

```mermaid
sequenceDiagram
    participant G as Gateway
    participant W as Window
    participant P as Person
    W->>G: which apps are installed?
    G-->>W: Workflows, keeps chats, made project 1
    Note over W: project 1 now shows as Workflows,<br/>tabs open or parked there move along
    P->>W: opens a chat of project 1 from Needs you
    W-->>P: Workflows, with that chat in a tab
```

Only the Issues layout draws tabs. The other layouts go on listing the app's
project, since they have no other way to reach its chats.

## State and events

Each Space owns a list of tabs and one front. An app's Space also has the last
answer to "what may this app open".

| Event | Allowed here | Not allowed here |
| --- | --- | --- |
| Open a tab, or choose one in a New tab | the tab opens and comes to the front | the whole step is dropped: same tabs, same front, same place shown |
| Bring forward a tab that is already open | it comes to the front | the same, since opening was decided when it opened |
| Close the front tab | right neighbour, else left, else the home | the same |
| Move tabs to another Space, or take one off the pill | they move | each one not allowed stays where it is |
| A new answer for an app | the next opening uses it | open tabs stay |
| No answer yet for an app | | nothing opens |
| An app's place closes | its tabs, parked tabs and answer go with it | the same |
| A tab for a place that has closed | | nothing changes |

A refused step may still put the keyboard focus back on what the Space shows,
as a click on its tab does.

A page that a person puts in a split follows its pane into that pane's Space, as it does today. That
is the person's act, so an app's allowance does not cover it.

Every step is one synchronous change of the store, so there is no wait inside
the model. Whoever asks Cedar about an app owns that wait, and hands over only
the latest answer.

A new chat has one wait, for a project the window has not read
(`onceListed` in `src/desktop/issues/adapters/store/project-tabs-commands.ts`):

```mermaid
stateDiagram-v2
    [*] --> Started: the project is listed
    [*] --> Reading: it is not
    Reading --> Started: listed now, and the person never left the tab
    Reading --> Left: another tab or view was in front, even for a moment
    Reading --> Unlisted: still not listed, or the read failed
    Started --> [*]
    Left --> [*]
    Unlisted --> [*]: the person is told
```

| Order | Result |
| --- | --- |
| Asked, project listed | the chat starts at once |
| Asked, read lists the project | the chat starts in that project |
| Asked, read fails or does not list it | nothing starts, and the person is told |
| Asked, person goes elsewhere, read answers | nothing starts |
| Asked, person goes elsewhere and comes back, read answers | nothing starts |
| Asked twice, both reads answer | one chat, since the first one is then in view |

## Requirements

- **SPACE-001** [property]: Every Space names exactly one home and, for every kind of tab, whether it may open there. A project, a set of loose tabs, the Library and an app never share an id, and an app's id reads back as that app.
- **SPACE-002** [property]: In every state reached by opening, choosing, closing and selecting tabs in each kind of Space, a tab that arrives is of a kind that Space allows, no tab is open twice, and the front is an open tab or the home.
- **SPACE-003** [property]: A step that opens a tab a Space does not allow changes nothing: not its tabs, its front, the place shown, the parked tabs, a parked tab on screen or the tab numbering. A new chat is not started for a Space that may not show it. Joining two Spaces moves the tabs the other one allows and leaves the rest where they are.
- **SPACE-004** [property]: An app opens nothing until an answer names it. After an answer it opens the kinds named, and web page history whenever web pages are named. An app that keeps no chats never holds a New tab: what is there is what the app opened. A later answer replaces the earlier one and closes no tab.
- **SPACE-005** [property]: A chat started in a place that is not a project belongs to no project. It is filed among the conversations, whichever project was viewed before. The one exception is an app that keeps chats: a chat started in its place belongs to the project made for that app.
- **SPACE-006** [property]: The project made for an app that keeps chats shows only as that app. Every way of asking for it opens the app's place, with the chat asked for in a tab there. Tabs opened or parked in it before the window knew move along once, and the shown one stays shown; the project's own home becomes the app's page, and its main chat is one more chat. In that place the person can open everything but tasks, whatever the app itself was allowed, unless the app shows its own New tab ([APPTAB-007](../desktop/app-tabs.md)), which offers what the app chose, and an app is still held to its own answer. A task of that project shows among all tasks. The app's page is always the first tab and has no close button. When the app is not pinned, the Projects page lists it, and its place stays while it is shown. The project of an app that keeps no chats is listed as a project only when it holds one.
  Required scenarios: an-app-and-its-chats-are-one-place
- **SPACE-007**: An app that is no longer listed takes its project with it. The gateway removes the project on uninstall ([PLUGIN-011](../gateway/plugins.md)) and the window reads its projects again when a listed app's project is gone from the list of apps, so the project never stays behind as one of the person's own, on Projects or in the sidebar. Nothing is read again while every app is still there and none has a project the window lacks (SPACE-008). If that read fails, the projects last read stay until the next one.
  Required scenarios: an-uninstalled-app-takes-its-project
- **SPACE-008** [property]: A new chat asked for in a place is made in that place's own project or not at all; it is never filed elsewhere because the window had not read that project yet. When an app is listed with a project the window has not read, the window reads its projects again, once for each time it hears the list of apps, and once more when its first read ends. A new chat asked for before that project is read waits for a read of its own. When the read lists the project the chat starts, unless the person has gone somewhere else meanwhile, even if they have come back. The window counts each change of what is in view, so a wait sees that it was left. When it does not, nothing starts, what was typed in the New tab stays, and the person is told. The new chat beside an artifact waits the same way. A split, which has no wait, opens nothing until the project is read. An app that asks for a new chat waits as it does for a chat not listed yet (APPTAB-004).
  Required scenarios: new-chat-in-an-app-just-added, project-not-read-starts-nothing, left-while-reading, asked-twice, split-opens-nothing, chat-beside-an-artifact

Projects and loose tabs keep the behaviour they had. PROJ-001 to PROJ-019 in
[project places](project-places.md) own it, and their checks did not change.

## Cost

Whether a kind may open is O(1) for a project, loose tabs and the Library, and
O(k) for an app with k kinds allowed, where k is at most the number of tab
kinds. Checking a step is O(t) for t tabs in that Space. Nothing is stored
beyond one short list for each app that has an answer.

Hiding the projects of apps is O(p + s) for p projects and s chats, done when
one of the lists changes.

## Verification

- SPACE-001 to 005: `src/desktop/issues/model/space.test.ts` and
  `src/desktop/issues/adapters/store/places-spaces.test.ts`.
- SPACE-006: the same two, whose walk also visits an app that keeps chats,
  `src/desktop/issues/adapters/store/app-projects.test.ts`,
  `src/desktop/issues/model/app-places.test.ts`,
  `spec_space_006_*` in `crates/nessa-app-package/tests/static_package.rs`, and
  `verification/eval/desktop/stories/app-place.ts` in the real window.
- SPACE-007: `src/desktop/issues/adapters/store/app-projects.test.ts`, and
  `verification/eval/desktop/stories/app-uninstalled-takes-project.ts` in the
  real window.
- SPACE-008: `src/desktop/issues/adapters/store/app-new-chat.test.ts`, which
  runs every order of asking, answering and leaving,
  `src/desktop/issues/ui/project-chats.test.tsx`,
  `src/desktop/issues/ui/use-app-places.test.tsx`, and
  `verification/eval/desktop/stories/app-new-chat.ts` in the real window.
