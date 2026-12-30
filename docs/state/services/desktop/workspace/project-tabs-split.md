---
id: desktop-workspace-project-tabs-split
title: Keep a project's tabs still beside a split
kind: statechart
status: implemented
sourceRevision: "5f0649f354687569764b4bf27ad10558e21765c9"
parent: desktop-workspace
summary: In the tabs view a chat can open beside the one a tab draws, and focus
  can move between the two. The tabs, and the project the sidebar marks, follow
  the workspace only once the drawn chat has left every pane.
sources:
  - docs/state/tla/services/desktop/workspace/SplitFollow.tla
  - src/desktop/issues/adapters/store/project-tabs-root.ts
  - src/desktop/issues/model/page-panes.ts
  - src/desktop/browser/page-slot.tsx
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/SplitFollow.tla
  config: tla/services/desktop/workspace/SplitFollow.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-02T05:43:12.003Z
  config: tla/services/desktop/workspace/SplitFollow.cfg
  modelDigest: 06992568e61d64921427d443ab9b6e7716bb5fe9d35a9cac3e4937e8575c580b
  states: 32
  held:
    - TypeOK
    - DrawnVisible
    - TabFocuses
    - StillBeside
  broke: []
  unchecked: []
---
# Keep a project's tabs still beside a split

A project page's front tab draws one chat. The person can open another chat
beside it, from this project or another one, and click between the two. The
tab strip and the sidebar's marked project stay as they are while the drawn
chat is still in a pane. They move only when that chat leaves the window.
When something opens another chat in its place, the tabs follow the focused
chat, as they always did ([project-tabs](project-tabs.md)).

When its pane closes, the other panes stay. The tab is handed on, where it
stands in the row, to a pane that belongs in this place: the focused one
first, else the first of the others (`leftBeside`, `handedOn`). A chat whose
own tab holds a split with more in it is passed over (`ownSplit`), so that
split is not lost. When every chat left is such a one, the page goes to that
tab and shows its split, without the pane that closed. A Recents entry
keeps every chat and terminal except a project's lead, which goes to its project. In a project a chat of
another project does not belong; when none of this one is free do the panes
move together to that chat's project (`carryPanes`). The lead has a tab of its
own and keeps it. Closing the last pane of a chat's or terminal's tab closes
the tab (`lastPaneIsItsTab`).

Parking a pane is closing it and parking what it showed, in one reduction
(`parkingPanes`), so the split and the parking spot never disagree
([split-chats](../../../../../design/features/desktop/split-chats.md)).

Before this, focusing the pane beside a split switched the whole page to that
chat's project, so the tab strip and the pinned lead flickered on every click
between the two.

## Who owns what

| Fact | Owner |
| --- | --- |
| The project shown and its front tab | Issues places slice |
| Which chats are in panes, and which pane has focus | the workspace's panes |
| Whether the tabs follow | the root reducer (`project-tabs-root.ts`), reading both in the same reduction |

## States and events

```mermaid
stateDiagram-v2
    [*] --> Drawn
    Drawn --> Split: open a chat beside
    Split --> Split: focus either pane
    Split --> Drawn: close the pane beside
    Split --> Drawn: close the drawn chat's pane, another of this place takes the tab
    Split --> Followed: close the drawn chat's pane, none of this place is left
    Drawn --> Followed: another chat replaces the drawn one
    Followed --> Drawn: the tabs now draw the focused chat
```

Choosing a tab still opens its chat in the focused pane, or focuses the pane
that already shows it.

## Browser pages in a split

A browser tab in front is drawn by the panes, as a chat is, so a chat, a
terminal or another page can stand beside it
([browser-tab-split](../../../../../design/features/desktop/browser-tab-split.md)).
A page is one live view, so it is a pane of one tab at most. While another tab
holds it, its own tab leaves the strip. The strip, the panes and the page's
project are settled in the same reduction (`settled` in `project-tabs-root.ts`
over `onePlaceEach` in `page-panes.ts`).

```mermaid
stateDiagram-v2
    [*] --> OwnTab: a page opens
    OwnTab --> Held: opened or dropped beside another tab's pane
    Held --> OwnTab: Open as a tab, or another thing takes its pane
    Held --> Closed: its pane closes, or the tab holding it closes
    OwnTab --> Closed: its tab closes
```

Splits end with the app: when Nessa starts again a page that stood in another
tab's split is a tab of its own in the place that held it.

A page may stand beside the coordinator, whose tab keeps a chat of the same
project out: that chat gets a tab of its own. `page-slot.tsx` moves the page's
element between panes without mounting it again, so the page stays loaded.

Every open page is mounted once, by `ui/kept-pages.tsx`, above the project that
is shown. A project page only offers the slot, so showing another project, a
Recents row or Tasks hides the page and coming back shows the same one.
`browser-residency.ts` alone lets a hidden page go. The host says how much memory
each page's process uses and how much room hidden pages have
(`src-tauri/src/preview_pane/memory.rs`); once they no longer fit, the one
hidden longest goes, never the one hidden last or one that
plays sound. A page let go this way leaves its last picture, shown while it
loads again; see [the page's picture](browser-tab-preview.md).

## Bounded rule model

Project p has two chats with tabs, d and e. x is a chat of another project.
There are at most two panes: the focused one and one beside it. Events are a
tab chosen, the other project shown, a chat opened elsewhere, a chat opened
beside, focus moved, and either pane closed. The model checks that the drawn
chat is always in a pane (`DrawnVisible`), that choosing a tab puts its chat
in the focused pane (`TabFocuses`), and that a workspace move that keeps the
drawn chat in a pane changes no tab and no project (`StillBeside`). The
negative controls are in
[project-tabs-split.mjs](../../../../../scripts/state-docs/probes/project-tabs-split.mjs).

## Model coverage

Disposition: direct model. The bounded rule model section names the modeled
owner slice and finite abstraction.

Excluded: All exclusions stated in the owning Bounded rule model section
remain outside verification.

The model follows the front tab only: that the closed chat's own tab leaves the
row is outside it, and so are more than two panes. `split-chats.test.ts` closes
and parks each of three, and `project-places-random.test.ts` checks after each
close and park that every other pane is still there. Browser pages are outside
this model. `page-panes.test.ts` checks every
arrangement of two pages over three tabs, and the random runs in
`project-tabs-root.test.ts` open, drop, close and park pages.

Source review scope: the follow rule in the root reducer, and the pages in panes. A model result
establishes bounded design safety only. The reducer is replayed in
`project-tabs-root.test.ts` (random runs with splits and focus moves), and
the window is checked by the conversation stress suite's `projectChats` step.
