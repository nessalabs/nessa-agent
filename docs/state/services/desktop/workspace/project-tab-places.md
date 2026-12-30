---
id: desktop-workspace-project-tab-places
title: Keep each tab, parked tab and split in one place
kind: statechart
status: implemented
sourceRevision: "474596adb11f44dea463e15324f0903373d13fc3"
parent: desktop-workspace
summary: A project's tabs sit in its strip, or parked on the pill at the strip's
  right end. One function says which tab is shown, scoped to the shown project,
  and the window's split layout always belongs to that tab. Switching tabs
  stashes the old layout and restores the new one without chats that have ended.
sources:
  - docs/state/tla/services/desktop/workspace/ProjectTabPlaces.tla
  - src/desktop/issues/adapters/store/places-slice.ts
  - src/desktop/issues/model/parked-tabs.ts
  - src/desktop/issues/model/project-tabs.ts
  - src/desktop/issues/adapters/store/project-tabs-root.ts
  - src/desktop/issues/ui/project-page.tsx
  - src/desktop/issues/ui/parked-dock.tsx
  - src/desktop/issues/ui/tab-strip.tsx
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ProjectTabPlaces.tla
  config: tla/services/desktop/workspace/ProjectTabPlaces.cfg
modelCheck:
  sourceRevision: "308444571d37b9cdd7ddfa18fe70dacfeef9d46a"
  checker: tlc-1.7.4
  date: 2026-12-18T10:24:24.570Z
  config: tla/services/desktop/workspace/ProjectTabPlaces.cfg
  modelDigest: 7e4f59c33edc3d1d21ea44b33e2a978dd86a06f56265d4d3f049c79fc518d818
  states: 742
  held:
    - TypeOK
    - OneHome
    - FrontExists
    - ShownScoped
    - LiveIsShown
    - ViewAlive
    - ParkingAlive
  broke: []
  unchecked: []
---
# Keep each tab, parked tab and split in one place

A project shows its coordinator chat (the lead) and its tabs in a strip. A
chat, terminal or browser tab can be parked: dragged onto the pill at the
strip's right end, where it stays for that project. Tasks, Chats, Artifacts
and History tabs act on their project's tabs, so they stay in the strip. Clicking a parked item shows it in place without
moving it back; dragging it onto the strip moves it back. A tab can hold
splits: several panes side by side.

## Who owns what

| Fact | Owner | How it changes |
| --- | --- | --- |
| A project's tabs and front tab | `projects[project]` in `places-slice.ts` | select, close, spin off, merge, unpark, session or terminal gone |
| Parked items and the one shown | `parking` in `places-slice.ts`, through `parked-tabs.ts` | park, show, hide, close, unpark, retitle; any other places action hides the shown one |
| Which tab is shown | `shownTab(places)`, the only reader | derived: the shown parked item when it belongs to the shown project, else the project's front tab |
| The layout on screen | `workspace.panes`, owned by the shown tab's key | `swapPanes` in `project-tabs-root.ts`, after every action that changes the key |
| Stashed layouts | `workspace.tabLayouts`, keyed like `shownTab().key` | saved on a key change; read back through `liveLayout`, which drops ended chats and terminals; dropped with their place |

Everything that asks "which tab is showing" (the drawn conversation, the tab
key for layouts, the keyboard close, ⌘L and Park, the per-tab layout hook)
calls `shownTab`. Before this page each kept its own copy, and the copies
disagreed about parked items from other projects.

## Moves

```mermaid
stateDiagram-v2
    [*] --> InStrip
    InStrip --> Parked: drag onto the pill, or ⌥⌘P
    Parked --> ShownParked: click it on the pill
    ShownParked --> Parked: any other place chosen
    Parked --> InStrip: drag onto the strip (a chat goes back to its own project)
    InStrip --> [*]: close
    Parked --> [*]: close, or its chat or terminal ended
    ShownParked --> [*]: close, or its chat or terminal ended
```

When the shown key changes to the same tab under a new key (parked from the
strip, or unparked), the layout moves with it. Otherwise the layout on screen
is stashed under the old key and the new key's layout is restored, keeping
only panes whose chat still exists.

## Model

`ProjectTabPlaces.tla` models two projects, two chat tabs that start in the
first, one extra chat that can be split into one layout at a time (the extra chat
and one tab can end), the strip
and front of each project, the parked items and the shown one, the shown
project, which chats exist, the layout on screen and where the extra chat's
layout is stashed. Every places change runs the same swap as the root wrapper. A
places action that keeps the parked front can still name another project
(parking that project's tab), which is what makes the project scoping
necessary.
Its invariants:

- **OneHome**: a tab is in at most one strip or parked once.
- **FrontExists**: a project's front tab is its lead or a tab in its strip.
- **ShownScoped**: a parked item is shown only in the project it was parked from.
- **LiveIsShown**: the layout on screen belongs to the shown key.
- **ViewAlive**: the layout on screen holds no chat that ended.
- **ParkingAlive**: no strip or parked item holds a chat that ended.

Six negative controls (`scripts/state-docs/probes/project-tab-places.mjs`)
each remove one guard and break the invariant it protects. Not modeled:
browser and terminal tabs (parked browsers stay mounted; a terminal follows the
chat rules), General spaces (they are projects keyed `~general/<id>`), and
reordering, which changes no place.

A browser page a tab holds in its split goes with that tab's layout when the
tab parks or moves ([pages in a split](project-tabs-split.md#browser-pages-in-a-split)).

The same moves run against the real reducers in `places-parking.test.ts`, and
the layout swap in `project-tabs-root.test.ts` and `tab-layouts.test.ts`.
`project-places-random.test.ts` runs random moves on the whole window's
store, with terminals, loose tab groups and artifacts, which the model leaves out.

When Nessa starts again, tabs and parked tabs are in the place they had
([after Nessa starts again](project-tabs.md#after-nessa-starts-again)). No
parked tab is shown, and the stashed layouts start empty.

A chat that has not started is renamed when its project moves to another
gateway. Every tab that names it follows, also an artifact tab whose chat is
hidden (`sessionsRenamed`).

In the code a place is keyed `project/tab`. The places slice owns which tab
is shown (`shownTab`) and adding a tab to a project unparks any parked tab
with the same key. Adding a chat or a terminal takes it out of every other
place, so a tab has one home. The workspace owns the stashed
layouts (`tabLayouts`): the root moves a stashed layout only when its tab
left its old key for exactly one new key, drops it when its place is gone,
and counts its panes as kept so their drafts survive. When the focused chat
or terminal lives in another project and the page follows it there, the old
tab keeps what was left beside that pane and the new tab shows it (its own
saved split when that split holds it, else alone). Within one project the
panes stay as they are and become the followed tab's, so the view does not
jump. An app's page has no project: with a project in front it opens
beside the tab's chat, or the coordinator when the tab shows none, and joins that
tab's layout. Switching gateways saves and restores the window's panes per
gateway (`panesByWorkspace`), which is outside this model.
