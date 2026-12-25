---
id: desktop-workspace-library-feed
title: Browse every artifact in the Library
kind: statechart
status: implemented
parent: desktop-workspace
summary: The Library page and a project's Artifacts tab read artifacts.list
  from every computer the window shows, a page at a time, and draw one list in
  the order the question's sort names, merged by that sort's key (recentAtMs for
  Recents, recordedAtMs otherwise). The feed reducer owns the list; an answer to
  an older question is dropped, and a row is drawn only once every computer that
  may hold rows above it has said what it holds. The focus view tells an
  artifact's gateway when it shows that artifact.
sources:
  - docs/state/tla/services/desktop/workspace/LibraryFeed.tla
  - src/desktop/library/model/library-feed.ts
  - src/desktop/library/model/library-ask.ts
  - src/desktop/library/ui/use-library-feed.ts
  - src/desktop/library/ui/library-page.tsx
  - src/desktop/library/ui/artifacts-tab.tsx
  - src/desktop/workspace/adapters/gateway/artifacts-gateway.ts
  - src/desktop/workspace/model/sidebar-view.ts
  - src/desktop/issues/model/project-tabs.ts
  - src/desktop/library/model/library-row.ts
  - src/desktop/library/model/library-place.ts
  - src/desktop/workspace/ui/artifacts/use-artifact.ts
sourceRevision: "3599a65277447a47339838eeefe627dcc38db041"
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/LibraryFeed.tla
  config: tla/services/desktop/workspace/LibraryFeed.cfg
modelCheck:
  sourceRevision: "c1968f862450edd853740b85230c2bc9b91b1b51"
  checker: tlc-1.7.4
  date: 2026-12-22T23:38:07.124Z
  config: tla/services/desktop/workspace/LibraryFeed.cfg
  modelDigest: de559a13aafa0877bd51f5951bfb2c851fa83d1fdd9eddb92ac25d9d21b4619f
  states: 605
  held:
    - TypeOK
    - Fresh
    - Prefix
    - WholeWhenDone
    - NoTwice
    - MenuFresh
    - NeverShrinks
  broke: []
  unchecked: []
---
# Browse every artifact in the Library

**Library** is a row in the Tasks sidebar, under Needs you. It opens a page
over the content, like Shared with you, that lists every artifact the
person's chats published, with three tabs: **Recents** (the default: sort
`recent`, the ones the person opened or that were published lately first),
**Artifacts** (sort `newest`) and **Projects** (a folder per project; a
folder lists that project's artifacts, newest first). A project page has an **Artifacts** tab that lists the same for
that project. Filters: **Type** (the artifact kinds that exist, each with its icon), **App**
(shown only when an app saved something: Any app and each such app by its
name), **From** (Anyone, Made for me, Shared with me) and a search over names. Opening a card
opens the artifact in the chat's focus view, or in the Issues layout as a
[tab beside the page](project-tabs.md#the-librarys-tabs). A Recents card shows how long
ago its gateway key `recentAtMs` was: "Opened 4m ago" when that key is the
person's open, "Updated 1h ago" otherwise. Before it, a grey word can say "Published" or "Only
here". Folders, that word and the **Where** filter are in the
[Library actions contract](../../../../../design/features/desktop/library-actions.md):
they decide what is drawn from this feed's rows, never what the feed asks,
except that an open folder is asked by its id.

The gateway's side is [LIBRARY-005 and
LIBRARY-006](../../../../../design/features/gateway/artifact-library.md): each
gateway pages its own artifact store, and says `whole: false` when it could not
tell whether the person may read one of the chats it met.

## One question, one list

What the view asks is one value, the **question**: its sort (the tab), where
(all, or one project), From, Type and the search. The feed holds, for each computer the
window shows (the computer filter applies), what it has answered and whether
it has more, and the rows drawn so far.

| event | what the feed does |
| --- | --- |
| a new question (filters, search, scope, the computers shown) | forgets every row and every answer; asks each computer for its first page |
| refresh (the page opens, the window gains focus, half a minute passed, something was arranged) | asks again from the first page, and on until the new list is as long as the drawn one; the rows drawn stay until then, or until every computer has no more, so a list that was scrolled keeps its length and its place |
| an answer to the question asked now | its rows wait behind that computer; rows are drawn while every computer with more has one waiting, the first by the sort's key: the row's `recentAtMs` (the gateway's own place) for Recents, `recordedAtMs` for newest |
| an answer to an older question | dropped |
| a computer does not answer | a line names the computer; in a refresh the rows last read from it stand in, otherwise its rows are left out; the others still draw |
| a computer says the person may not read it | its rows are left out, also in a refresh |
| a cursor refused as from another listing | the view refreshes from the first page |
| scrolled near the end | the computers with nothing waiting and more to give are asked for their next page |

A page may hold fewer rows than asked for while it says there is more, so
the feed pages on `next`, never on how many rows came.

The window never works out a Recents place itself: the gateway orders a
Recents page by `max(recent_ms, the person's mark)` and gives each row that
key as `recentAtMs` ([artifact-recents.md](../../gateway/artifact-recents.md)).
A merge by `recordedAtMs` would draw an older row that was opened lately after
newer ones another computer had already drawn, and a later page would have
to slot it above them.

## The Type menu offers what exists

The Type menu lists "Any type" and only the kinds there is something of,
each with its icon, not the whole catalog. The gateway knows which: a first
page (no cursor) also names `kinds`, the kinds of every artifact that passes
the question's other filters (where, From, search) but not Type, so picking
a type never hides the others from the menu. A gateway with more than 4,096
chats holding a matching artifact (readable or not) says nothing, and then
nothing is known.

The App menu works the same way from the first page's `apps`, the ids of
the apps that saved an artifact passing every other filter, named as the
window names an installed app (`appName`). When a computer says nothing about
apps, the menu offers the apps of the rows on screen. With no app to offer it
is not shown.

The feed keeps what each computer said with its first page: still out, a
list, or unknown; a computer that refused shows no rows and offers no kind.
Once every computer has answered, the menu offers the union in the catalog's
order, or every kind when one of them did not know. Until then it keeps
what it offered for the last question, as a refresh keeps the rows drawn,
so the menu does not flicker while a filter changes; before the first
answers it offers only "Any type". The type chosen stays
in the menu even when nothing of it is left, so the menu still shows it.

## Telling the gateway an artifact was opened

The chat's artifact focus view is where an artifact is shown, whichever path
opened it (a chat chip, a Library card, Outputs, an agent's window change).
Each time it shows an artifact it calls `artifacts.markOpened` on that
artifact's computer, once per artifact shown. The call is fire and forget:
its answer and any failure change nothing on screen, and the gateway alone
decides whether a mark is written (the forward limit and admission). There
is no state to drop: Recents reads the mark on its next first page, when the
Library opens again or the window gains focus.

```mermaid
sequenceDiagram
    participant P as Person
    participant V as Library view (feed reducer)
    participant A as Gateway A
    participant B as Gateway B
    P->>V: opens Library
    V->>A: artifacts.list {sort newest}
    V->>B: artifacts.list {sort newest}
    A-->>V: rows a1 a2, next
    Note over V: nothing drawn: B may hold newer rows
    B-->>V: rows b1, no next
    Note over V: draws a1 b1 a2 by recordedAtMs
    P->>V: types in Search
    V->>A: artifacts.list {query}
    A-->>V: the first answer, late
    Note over V: dropped: asked for the old question
```

## Model

`LibraryFeed.tla` checks the feed with two computers whose times
interleave, one-row pages, answers in any order and a new question at any
moment. Question 1 is sort `newest`, question 2 sort `recent`, whose rows are
ordered by their place `p` and not by when each was recorded `t`; the merge
uses the question's key:

- `Fresh`: every drawn row answers the question asked now.
- `Prefix`: what is drawn is the start of the whole merged list, so a later
  page never puts a row above one already drawn.
- `WholeWhenDone`: once no computer has more, every row is drawn.
- `NoTwice`: a row is drawn once.
- `NeverShrinks`: until the question changes, a refresh or a computer that does
  not answer never leaves fewer rows drawn. It fails when the held rows are let
  go at the first pages, and when a failed computer's held rows are dropped.
- `MenuFresh`: once every computer has answered the question's first page,
  the Type menu offers exactly that question's kinds (every kind when one
  computer did not know); before then, only what some question offered, or
  nothing before the first answers.

The negative controls in `scripts/state-docs/probes/library-feed.mjs`
remove each guard and each breaks its rule. The reducer's exhaustive
transition tests (`library-feed.property.test.ts`) play every ordering of
the same events against the real reducer. The App menu's `apps` are kept by the
same rule as `MenuFresh`; the model does not carry them, and the property
test checks them against the real reducer. The property
test also checks that something is still being read while old rows are kept.
