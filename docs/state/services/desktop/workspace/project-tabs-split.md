---
id: desktop-workspace-project-tabs-split
title: Keep a project's tabs still beside a split
kind: statechart
status: implemented
parent: desktop-workspace
summary: In the tabs view a chat can open beside the one a tab draws, and focus
  can move between the two. The tabs, and the project the sidebar marks, follow
  the workspace only once the drawn chat has left every pane.
sources:
  - docs/state/tla/services/desktop/workspace/SplitFollow.tla
  - src/desktop/issues/adapters/store/project-tabs-root.ts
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
chat is still in a pane. They move only when that chat leaves the window: its
pane closes, or something opens another chat in its place. Then the tabs
follow the focused chat, as they always did
([project-tabs](project-tabs.md)).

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
    Split --> Followed: close the drawn chat's pane
    Drawn --> Followed: another chat replaces the drawn one
    Followed --> Drawn: the tabs now draw the focused chat
```

Choosing a tab still opens its chat in the focused pane, or focuses the pane
that already shows it.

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

Source review scope: the follow rule in the root reducer. A model result
establishes bounded design safety only. The reducer is replayed in
`project-tabs-root.test.ts` (random runs with splits and focus moves), and
the window is checked by the conversation stress suite's `projectChats` step.
