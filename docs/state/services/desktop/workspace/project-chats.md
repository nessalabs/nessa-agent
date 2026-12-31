---
id: desktop-workspace-project-chats
title: Find a project's chats again from its Chats tab
kind: statechart
status: implemented
parent: desktop-workspace
summary: The Chats tab of a project page lists the project's chats by status. A
  click peeks at a chat, live, over the list; opening it turns the Chats tab
  into that chat, and Command-click opens it in a tab behind. The places slice
  owns the tabs, the peek and the sort; the session summaries own every row.
sources:
  - docs/state/tla/services/desktop/workspace/ProjectChats.tla
  - src/desktop/issues/model/project-tabs.ts
  - src/desktop/issues/model/project-chats.ts
  - src/desktop/issues/adapters/store/places-slice.ts
  - src/desktop/issues/adapters/store/project-tabs-root.ts
  - src/desktop/issues/ui/project-chats.tsx
  - src/desktop/issues/ui/project-page.tsx
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ProjectChats.tla
  config: tla/services/desktop/workspace/ProjectChats.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-02T04:57:08.740Z
  config: tla/services/desktop/workspace/ProjectChats.cfg
  modelDigest: 5f04f3cfb71b2e951e750f5749c599bf3e2b55c37915ecbdee5e856137db829c
  states: 290
  held:
    - TypeOK
    - FrontIsOpen
    - NoTwice
    - DrawnIsInFront
    - PickLeavesList
    - PeekOnChats
    - NoDeletedDrawn
    - PickReplacesChats
    - PickTabBehind
  broke: []
  unchecked: []
---
# Find a project's chats again from its Chats tab

A chat started in a project shows in a tab. Once its tab closes, the **Chats**
tab is how the person finds it again. A New tab's Chats tile opens it, and like Tasks there
is only ever one per project.

The tab is a list, with no composer. Its header reads "Chats", then a search
field, a sort button and a **New chat** button. The project's coordinator sits
alone at the top; the rest are grouped as **Reminders**, **Needs you**,
**Working**, **Set aside** and **Earlier**. A row is the agent's mark on a tile,
the chat's title, the last thing it said, and how long ago. A chat the person set
aside is only in Set aside, and in Reminders from its time on
([reminders](../../../../../design/features/desktop/chat-reminders.md)); its row
says when. Pointing at a row shows a button to set a reminder, and no card.

- **Click: peek.** The chat opens over the list in the focus view, live: the
  workspace's focused pane draws it there, so the person can read it and
  reply, then close it and click the next. J and K (or the arrows) step the
  peek to the next or previous chat in the list's order. The Chats tab keeps
  its peek as Tasks keeps a task page: leave and come back, and it is open.
- **Open.** The expand button in the peek, Command-Return, or Return on a row
  opens the chat. The lead brings the lead tab forward; a chat that already
  has a tab brings that tab forward; any other chat takes the Chats tab's
  place in the row, so browsing never piles up tabs. The peek ends.
- **Command-click.** The chat opens in a tab just right of Chats, behind it,
  and the list stays in front. An open chat's tab is left where it is.
- **New chat.** Starts a fresh chat in the project, as a New tab's New chat tile does.
- **Sort.** Last activity (the default), name A to Z, or date created. It
  orders every group except Working, which keeps the newest first. Each
  project keeps its own sort while the window is open.

The keys (J, K, Space, Return, Command-Return, Escape) are not shown anywhere
in the window.

## Who owns what

| Fact | Owner | How the page reads it |
| --- | --- | --- |
| Whether the Chats tab is open, where it stands, and the chat it peeks at | Issues places slice (`projects`), changed only by `model/project-tabs.ts` | `selectProjectTabs` |
| The list's sort, per project | Issues places slice (`sorts`) | `selectChatsSort` |
| The search text | the Chats page itself, while it shows | component state |
| Each row's title, preview, status and agent | the workspace's session summaries | `selectSession` |
| Which chats are set aside, and until when | the gateway, for each person | `useReminders` |
| Which conversation is drawn | the workspace's focused pane | `selectInFront` |

The list keeps no copy of a session. It groups and sorts the summaries the
workspace holds each time they change (`model/project-chats.ts`).

## States and events

```mermaid
stateDiagram-v2
    [*] --> Lead
    Lead --> Chats: + Chats
    Chats --> Peek: click a chat
    Peek --> Peek: J or K, another chat
    Peek --> Chats: close
    Peek --> Lead: open the coordinator
    Peek --> Chat: open a chat with no tab (Chats becomes it)
    Peek --> OpenChat: open a chat with a tab
    Chats --> Chats: Command-click (tab opens behind)
    Chat --> Chats: + Chats
    OpenChat --> Chats: select Chats
```

Peeking and opening are each one synchronous change of the store: the places
slice moves the tabs and, in the same reduction, the root reducer opens the
conversation in the workspace's pane (`openSession`). The peek draws the same
panes a chat tab does, inside the focus view, so it is the chat itself, not a
copy. Closing the peek leaves the pane as it is, hidden behind the list, as
Tasks does. A deleted session's peek ends as its tab closes. Nothing here
waits on the gateway, so no answer can come back late.

## Scale

The list draws the project's chats, which can run to thousands. Rows are
grouped and sorted once per change of the summaries, and rows out of view
are neither laid out nor painted (`content-visibility: auto`).

## Bounded rule model

The model follows one project: its lead, one thread with a chat tab, the
Chats tab with the chat it peeks at, and one tab that draws no conversation
(standing for Tasks, a task and a browser), with the workspace bringing the
lead, the thread or an outside conversation forward by itself and the thread
being deleted. It checks that the front tab is open (`FrontIsOpen`), that no
tab is open twice (`NoTwice`), that a front tab that draws a conversation
(a peek included) shows it (`DrawnIsInFront`), that opening a chat leaves the
list (`PickLeavesList`), that a peek lives only on the Chats tab
(`PeekOnChats`), and that a deleted thread is neither drawn nor peeked at
(`NoDeletedDrawn`). Two rules are about a single step and are recorded in
flags: opening a chat with no tab puts it where the Chats tab stood
(`PickReplacesChats`), and Command-click opens behind, just right of Chats
(`PickTabBehind`). The rest of a project's tabs, and leaving the project, are
modelled in [project-tabs](project-tabs.md). The negative controls are in
[project-chats.mjs](../../../../../scripts/state-docs/probes/project-chats.mjs).

Search, sort, grouping and the keys are covered by unit tests, not the model.

## Model coverage

Disposition: direct model. The bounded rule model section names the modeled
owner slice and finite abstraction.

Excluded: All exclusions stated in the owning Bounded rule model section
remain outside verification.

Source review scope: the Chats tab as built. A model result establishes
bounded design safety only. The reducer's transitions are replayed in
`project-tabs-root.test.ts`, and the window is checked by the conversation
stress suite's `projectChats` step.
