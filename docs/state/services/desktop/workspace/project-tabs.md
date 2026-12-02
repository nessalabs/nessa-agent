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
  - src/desktop/issues/adapters/store/places-slice.ts
  - src/desktop/issues/adapters/store/project-tabs-root.ts
  - src/desktop/issues/adapters/store/project-tabs-commands.ts
  - src/desktop/issues/ui/project-page.tsx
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
+ menu adds the other kinds, each at most once per subject:

- **Tasks**, the project's list or board, with a task page held inside it.
- **A task**, opened with Command-click on a task anywhere (a list row, a
  sub-task row, a board card, the "part of" link). It opens behind the tab in
  front.
- **A chat**, a new chat in the project, or a thread the workspace brings
  forward.
- **A browser**, drawn by the window's native browser view.

One click on a project in the sidebar brings back the tab that was last in
front there. A double click always goes to the lead with the caret in its
composer. Closing the front tab hands the front to its right neighbour, else
its left, else the lead.

## Who owns what

| Fact | Owner | How the page reads it |
| --- | --- | --- |
| Which place shows (all tasks, a task page, a project, the panes) | Issues places slice (`shown`) | `selectIssuesShown` |
| Each project's tabs and its front tab | Issues places slice (`projects`), changed only by `model/project-tabs.ts` | `selectProjectTabs` |
| Whether the New task dialog is open | Issues places slice (`creating`) | `selectCreating` |
| Which conversation is drawn in the panes | the workspace's focused pane | `selectInFront` |
| A tab's label (task title and status, chat title) | the Issues copies and the session summaries | `useTabLabel` |

The tabs never keep a copy of a title or a status. A chat tab holds only its
session id; a task tab only its issue id.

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
        Lead --> Tasks: + Tasks, Command-N
        Tasks --> TaskPage: click a task
        TaskPage --> Tasks: Back
        Tasks --> TaskTab: select a task tab
        TaskTab --> Tasks: Back
        Lead --> Chat: + New chat, a thread comes forward
        Chat --> Lead: close (no neighbour)
    }
```

- **Tabs that draw a conversation.** The lead and a chat tab draw the
  workspace's panes. Moving to one of them opens its conversation in the
  focused pane in the same reduction (`channelOpened` for the lead, with the
  draft id minted by the command; `openSession` or `draftCreated` for a
  chat). A task, Tasks and a browser leave the pane alone.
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
  opens or selects the Tasks tab (the same move as + Tasks) and the dialog
  opens there.

Nothing here waits on the gateway, so no answer can come back late. Every
move is a synchronous change of the store, and the one async source, the
workspace's own pane changes, is read after each reduction rather than
remembered.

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
a project is the + Tasks move. Tab labels, drawing and keyboard focus are left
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
