---
id: desktop-workspace-issues-agents
title: Talk to each project's coordinator from the Agents place
kind: statechart
status: implemented
parent: desktop-workspace
summary: The Issues layout's Agents place lists one row per project coordinator
  beside the real panes; the current row, the rows listed and the narrow chat
  step are all read from the focused pane, the sessions and the place, so the
  place keeps no copy of any of them.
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
  date: 2026-11-30T14:05:44.556Z
  config: tla/services/desktop/workspace/IssuesAgents.cfg
  modelDigest: 65994480f7ac0a75bb4751f91290ed9346125abb5e196773f79ab8be70c6865b
  states: 514
  held:
    - ChooseStays
    - OneCurrent
    - OneStart
    - RowsAreCoordinators
    - FilterHonest
    - NarrowChatHasFocus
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

The place keeps nothing of its own except whether, in a narrow window, the
person has chosen a row since the place opened. Everything else it reads.

| Fact | Owner | How the place reads it |
| --- | --- | --- |
| Which place shows (`agents {filter}`) | Issues places slice | `selectIssuesShown` |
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
        List --> Chat: choose a row (narrow window)
        Chat --> List: back, or the chat closes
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
  button. It shows the chat only once a row was chosen and a chat still has
  focus: if that chat closes, the list comes back. A chat is a listed session
  or a project's coordinator; closing the last pane leaves a fresh draft in
  it, which is neither, so the list comes back then too.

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
(`FilterHonest`), that a narrow window never shows an empty chat or the
fresh draft a closed last pane leaves (`NarrowChatHasFocus`). Choosing a project leaves the place and forgets the
narrow choice; the places slice's tests check that transition.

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
