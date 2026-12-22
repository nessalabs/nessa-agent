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
| App | the app itself | only what the policy engine allowed that app |

Opening, closing, moving, parking and remembering tabs is one set of
functions for all four (`src/desktop/issues/model/project-tabs.ts`), and
which place may do what is one table (`src/desktop/issues/model/space.ts`).

Projects, loose tabs and apps are on the model. The Library keeps the page it
has today, and showing its tabs is a later piece. How an app is allowed a tab
is in [an app's tabs](../desktop/app-tabs.md).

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

## Requirements

- **SPACE-001** [property]: Every Space names exactly one home and, for every kind of tab, whether it may open there. A project, a set of loose tabs, the Library and an app never share an id, and an app's id reads back as that app.
- **SPACE-002** [property]: In every state reached by opening, choosing, closing and selecting tabs in each kind of Space, a tab that arrives is of a kind that Space allows, no tab is open twice, and the front is an open tab or the home.
- **SPACE-003** [property]: A step that opens a tab a Space does not allow changes nothing: not its tabs, its front, the place shown, the parked tabs, a parked tab on screen or the tab numbering. A new chat is not started for a Space that may not show it. Joining two Spaces moves the tabs the other one allows and leaves the rest where they are.
- **SPACE-004** [property]: An app opens nothing until an answer names it. After an answer it opens the kinds named, and web page history whenever web pages are named. It never holds a New tab: what is there is what the app opened. A later answer replaces the earlier one and closes no tab.
- **SPACE-005** [property]: A chat started in a place that is not a project belongs to no project. It is filed among the conversations, whichever project was viewed before.

Projects and loose tabs keep the behaviour they had. PROJ-001 to PROJ-019 in
[project places](project-places.md) own it, and their checks did not change.

## Cost

Whether a kind may open is O(1) for a project, loose tabs and the Library, and
O(k) for an app with k kinds allowed, where k is at most the number of tab
kinds. Checking a step is O(t) for t tabs in that Space. Nothing is stored
beyond one short list for each app that has an answer.
