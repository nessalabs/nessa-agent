---
id: desktop-workspace-issues-agents
title: Talk to each project's coordinator from the Agents place
kind: statechart
status: implemented
parent: desktop-workspace
summary: The Issues layout's Agents place lists one row per project coordinator
  beside the real panes; the current row and the rows listed are read from the
  focused pane and the sessions, and the narrow chat step is owned by the
  places slice and set by the open and close events themselves.
sources:
  - docs/state/tla/services/desktop/workspace/IssuesAgents.tla
  - src/desktop/issues/model/agents-place.ts
  - src/desktop/issues/adapters/store/agents-rows.ts
  - src/desktop/issues/adapters/store/places-slice.ts
  - src/desktop/issues/ui/agents-place.tsx
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/IssuesAgents.tla
  config: tla/services/desktop/workspace/IssuesAgents.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-11-30T14:29:51.420Z
  config: tla/services/desktop/workspace/IssuesAgents.cfg
  modelDigest: acce113d1961495722b7e9b11635002fa4f264dfce56e921c2dcc64e54d5eb53
  states: 982
  held:
    - ChooseStays
    - OneCurrent
    - OneStart
    - RowsAreCoordinators
    - FilterHonest
    - NarrowChatHasFocus
    - CloseShowsList
    - OpenShowsChat
  broke: []
  unchecked: []
---
# Talk to each project's coordinator from the Agents place

The Issues layout has a place called **Agents**. It is a list of 300 px on
the left and the window's own panes on the right. Each row is one project's
coordinator: the agent the person talks to, which opens issues and hands
them to threads. Threads are reached through their issues, not listed here.
There is no second chat: choosing a row opens the coordinator's chat in the
panes, the same chat the rest of the app shows.

Shift-Command-A goes to this place while the Issues layout is on (the
layout sets `SidebarRegion.showAgents`). It never opens the workspace's
agents overview.

## Who owns what

The place keeps nothing of its own. Its one fact that is not read from
someone else, whether a narrow window shows the chat, belongs to the Issues
places slice next to the place itself.

| Fact | Owner | How the place reads it |
| --- | --- | --- |
| Which place shows (`agents {filter}`) | Issues places slice | `selectIssuesShown` |
| Whether a narrow window shows the chat | Issues places slice, set by `withAgentsChat` when anything new comes in front | `selectAgentsChat` |
| Which projects have a coordinator, and its id | the workspace's channels | `coordinatorConversationId`, `coordinatorOn` |
| What the coordinator is doing | the coordinator's session summary | status, unread, preview, updatedAt |
| Which row is current | the workspace's focused pane | the row whose coordinator id is focused |
| Which issues the coordinator has open | the Issues copies | `selectIssuesOfThread` |

A project whose coordinator is switched off, or that has none set up yet
(Conversations until its coordinator is turned on), has no row. A project whose
coordinator has not begun yet has a row that says it starts with the first
message. Choosing it opens the coordinator's chat under the coordinator's
own id (`openChannel`), so choosing it twice never starts two.

## States and events

```mermaid
stateDiagram-v2
    [*] --> Issues
    Issues --> Agents: Shift-Command-A or the Agents row
    Panes --> Agents: Shift-Command-A or the Agents row
    Agents --> Agents: choose a row, or any chat opens
    Agents --> Issues: choose a project
    Panes --> Issues: choose a project
    state Agents {
        [*] --> List
        List --> Chat: any chat opens (a row, a link, Command-N)
        Chat --> List: back, or a pane closes
    }
```

- **Choose a row.** The coordinator's chat opens in the focused pane, or
  beside with Command-Return. The place stays Agents: opening a chat keeps
  `agents`, as it keeps it for every other chat opened from here.
- **Rows move by what the coordinator does.** They are read in the
  overview's order: waiting on the person, working, finished and not
  opened, then the rest, newest first. The current row stays current when
  it moves, because it is found by id.
- **The filter.** `agents {filter: "needsYou"}` lists only coordinators
  that wait on the person.
- **A narrow window** (under 760 px) shows the list, or the chat with a back
  button. The places slice decides which from the events, not from what has
  focus: anything coming in front while the place shows (a row, a link in
  the chat, a new chat with Command-N, a terminal with Command-J, a new
  project's coordinator) shows the panes, as long as a pane has focus,
  whatever it holds. `withAgentsChat` reads that from the workspace's own
  item in front before and after each action, so no list of opening actions
  can miss one; a pane closing, Back, and
  showing the place again bring the list back. Focus alone cannot tell
  these apart, because closing the last pane and Command-N both leave a
  fresh draft focused.

Nothing here waits on the gateway, so there is no answer that could come
back late. Choosing a row is a synchronous change of the workspace, and the
rows are a selector over facts the workspace and the Issues copies already
own.

## Scale

Rows are projects, not sessions. The selector walks the session summaries
once per change of the sessions or channels (memoized) to find each
coordinator, and the list is a fixed-height virtual list, so 10,000 sessions
draw a screenful of rows.

## Bounded rule model

The model follows two projects, one coordinator begun and one not, one other
thread, a narrow window (a wide one shows list and chat together and has no
chat step), the needs-you filter, and a project going away. It checks that
choosing a row stays in the place (`ChooseStays`), that
at most one row is current and it is the focused chat's (`OneCurrent`), that
a coordinator is never started twice (`OneStart`), that rows are live
projects only (`RowsAreCoordinators`), that the filter lists only what waits
(`FilterHonest`), that a narrow window never shows an empty chat
(`NarrowChatHasFocus`), that closing a pane or Back always brings the list
back whatever has focus after (`CloseShowsList`), and that a chat opened in
the place is shown, a fresh draft included (`OpenShowsChat`). Choosing a
project leaves the place and forgets the narrow choice; the places slice's
tests check that transition.

It leaves out how rows draw, their order (the overview's `readingOrder`
rule, checked by its own tests), and the chat itself. The negative controls
are in
[issues-desktop.mjs](../../../../../scripts/state-docs/probes/issues-desktop.mjs).

## Model coverage

Disposition: direct model. The bounded rule model section names the modeled
owner slice and finite abstraction.

Excluded: All exclusions stated in the owning Bounded rule model section
remain outside verification.

Source review scope: the Agents place as built. A model result establishes
bounded design safety only. Browser appearance and interaction are checked
by `verification/desktop/scripts/issues-agents.mjs`.
