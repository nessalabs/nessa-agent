---
id: desktop-workspace-places-screen
title: Show Places as a screen of its own
kind: statechart
status: implemented
parent: desktop-workspace
summary: nessa's mark turns the window from Tasks (the chats) to Places, a
  screen of its own with the places in the sidebar and the chosen place's page
  beside it. Work brought in front turns it back to Tasks; the window's columns
  changing never does. A page shows no right panel or session list controls and
  declines their keys.
sources:
  - docs/state/tla/services/desktop/workspace/PlacesScreen.tla
  - src/desktop/workspace/model/sidebar-view.ts
  - src/desktop/workspace/ui/chrome/sidebar-view.tsx
  - src/desktop/workspace/ui/layouts/use-workspace-window.ts
  - src/desktop/workspace/ui/layouts/workspace-layout.tsx
  - src/desktop/library/ui/library-row.tsx
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/PlacesScreen.tla
  config: tla/services/desktop/workspace/PlacesScreen.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-22T20:48:12.954Z
  config: tla/services/desktop/workspace/PlacesScreen.cfg
  modelDigest: 00491bb47305548a05bf51844469a2dce24bc494e6df75a976df5842d9890dca
  states: 1609
  held:
    - TypeOK
    - NothingHiddenUnderPage
    - ColumnsKeepScreen
    - NoColumnControlsOnPage
    - PageOwnsTheWindow
    - PanelWaitsUnderPage
    - WorkSeen
  broke: []
  unchecked: []
---
# Show Places as a screen of its own

The window has two screens. **Tasks** is where a person talks to agents: the
layout's own sidebar, the session list, the chats and the right panel.
**Places** is everything else the window holds, one row per place (Devices
for now) in the sidebar and the chosen place's page beside it. nessa's mark
at the sidebar's foot flips between them. [Shared with you](shared-with-you.md)
and the [Library](library-feed.md) are pages like a place's, shown beside the
Tasks sidebar; opening an artifact from the Library brings its chat in front. In the Issues
layout the Library is a [Space with tabs](project-tabs.md#the-librarys-tabs)
instead, and the artifact opens there. The Library also
holds one [published page's settings](../../../../../design/features/desktop/share.md):
the same screen with a `page` named in the opening its state carries, so the Library row and its
breadcrumb lead back to the whole list. The model has one Library state for both,
because every rule here holds the same with or without a page named.

```mermaid
stateDiagram-v2
    [*] --> Tasks
    Tasks --> Places: the mark, a Places row, a place opened by an agent
    Places --> Tasks: the mark
    Tasks --> Shared: Shared with you
    Shared --> Places: the mark
    Places --> Tasks: work brought in front
    Shared --> Tasks: work brought in front
    Tasks --> Library: the Library row, or another part of the window (on a tab, with Where chosen)
    Library --> Tasks: work brought in front (an artifact opened)
    Tasks --> PageSettings: All settings, from an artifact's Share box
    Library --> PageSettings: a published page's settings
    PageSettings --> Library: Library, or the page deleted
    PageSettings --> Tasks: work brought in front
    Places --> Places: the sidebar shown, hidden, dragged or folded; a column changed by an agent or the window's width; the panel or list key (declined); the switcher's key
    Shared --> Shared: the same
    Library --> Library: the same, or the chat behind it deleted elsewhere
```

## Who owns what

| Fact | Owner |
| --- | --- |
| Which screen shows, and which place | `nextSidebarView` in `workspace/model/sidebar-view.ts`, held once per window by `useSidebarViewState` |
| What a window key does while a page shows | `pageKey` in the same file, given what the layout has (a session list or not): it acts there, it is declined, it only asks, or it turns back to Tasks |
| The columns (sidebar, list, panel, maximized) | the workspace store and the window, as before; Places reads them and changes one thing only: |
| Docking a maximized panel when work brings the window back from a page | `useSidebarViewState`'s dispatch, the one way every `workspaceMoved` passes (keys, the switcher's pick, Shared with you, the store watching what is in front) |

## What turns back to Tasks

Work brought in front, so nothing opens out of sight under a page: a chat
opened or focused by a key, a notice, an agent or the switcher's pick, the
Agents overview, a new channel, a project chosen in the Tasks sidebar (it
shows beside Shared with you), and any window key that acts on the chats (a
new chat, a pane closed, focused or split, chat details). A key that asks
for the chat already in front still turns back, because the person asked to
see it.

## What does not

The chat in front going away by itself: deleted from another client, or no
longer listed. The window falls back to another chat or a new one under the
page, and nobody asked for that one (`chatInFrontWent`). Work brought in front
after it still turns back.

The page is not made of the window's columns either, so changing them leaves
it where it is:

- the sidebar's button or key, dragging its edge, and the window's width
  folding it;
- the session list or the right panel opened, closed or maximized by an
  agent or by the window's width;
- the right panel and session list keys, which a page declines, and Escape,
  which docks a maximized panel only on Tasks;
- a key that acts on the chats but declines (a fourth pane that is not
  there): it turns nothing back and docks nothing;
- the switcher's keys, which only ask, and search where the layout has no
  session list, since there it opens the switcher.

On a page the titlebar shows only the sidebar's button. The right panel and
its maximize button and the session list's button are not drawn, and the
right panel itself is not drawn, even when it was left maximized, nor its
resize edge, so the keyboard cannot reach it under the page. Its state
is kept: it is there, as it was, when Tasks comes back. Whatever turns
back to Tasks for work (an acting key, the switcher's pick, Shared with you,
anything the store brings in front) docks a maximized panel, so what it
brings is seen; the mark alone brings the panel back as it was, with the
caret in it.

A page is fitted to the window as what it draws: the sidebar beside one
page, with no session list, no panes and no right panel, so a narrow window
folds the sidebar only when the page itself has no room. Tasks and a page
are fitted apart (`ColumnFit`), each remembering the room it last saw, so a
trip to a page refits Tasks only if its room or pane count changed, or the
stored sidebar is not as Tasks left it: a sidebar the person showed in a
narrow window stays shown, unless the window grew too narrow even for the
page and folded it there.

The page is a cover (`ui/cover.ts`): what it stands over (the chats, the
overview, the New channel flow and the right panel) stays mounted, out of
reach and unpainted. Those regions are always mounted, so the covering taken
when the page opens holds whatever the columns do after.

## Model

`PlacesScreen.tla` drives every input above in any order:

- `NothingHiddenUnderPage`: while a page shows, nothing new was brought in
  front since it opened.
- `ColumnsKeepScreen`: a column change, a declined key, a key that only
  asks or the chat in front going away never changes the screen.
- `NoColumnControlsOnPage`: a page offers no right panel or session list
  controls.
- `PageOwnsTheWindow`: on a page the sidebar can be reached and the right
  panel is not drawn, maximized or not.
- `PanelWaitsUnderPage`: nothing the person does on a page (the sidebar's
  button, a declined key, Escape, the switcher's key) changes the panel
  waiting under it.
- `WorkSeen`: work brought in front from a page is never left under a
  maximized panel.

The negative controls in `scripts/state-docs/probes/places-screen.mjs` remove
each guard and each breaks its rule. `sidebar-view.test.ts` runs every event
from every state of the reducer and every window key through `pageKey`.
`layouts.test.tsx` drives the window's keys, buttons and Escape on a page
over a maximized panel. The eval story SIDEBAR-002
(`verification/eval/desktop/stories/places-screen.ts`) clicks the sidebar's
button, drags its edge, narrows the window and presses the panel's key on
Devices in a real browser and checks it stays.
