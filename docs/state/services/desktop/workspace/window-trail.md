---
id: desktop-workspace-window-trail
title: Go back and forward in the window
kind: statechart
status: implemented
sourceRevision: "8a839304f4ba670f87d00032d0fcfff2cb7738bf"
parent: desktop-workspace
summary: The window writes down each place once it is in front. Back and
  forward move along that trail, pass over places that no longer exist, and
  settle on whatever the window really shows.
sources:
  - design/features/desktop/window-trail.md
  - src/desktop/workspace/model/window-trail.ts
  - src/desktop/workspace/model/window-trail.test.ts
  - src/desktop/workspace/model/sidebar-view.ts
  - src/desktop/workspace/adapters/store/window-places.ts
  - src/desktop/issues/adapters/store/window-places.ts
  - src/desktop/workspace/ui/layouts/use-window-trail.ts
  - src/desktop/workspace/ui/layouts/workspace-layout.tsx
diagramLinks: {}
---
# Go back and forward in the window

The trail is a list of places and a mark on the current one. It never decides
what is in front. It reads that after each change on screen, and asks for a
place the same way a click does.

## Who owns what

| Fact | Owner |
| --- | --- |
| The steps, the current step, and a move that has not settled | `useWindowTrail`, one per window layout, through `nextTrail` |
| What is in front | The page view (`sidebar-view.ts`), the workspace store's content and panes, and in the Issues layout the places slice |
| How a place is named, whether it still exists, and how it is shown | `window-places.ts` of the workspace, and of Issues for its layout |
| Whether a button is enabled | Nobody keeps it: `reach` answers from the trail and the state each time |

```mermaid card=lifecycle title="The trail"
stateDiagram-v2
    [*] --> Empty
    Empty --> Settled: a place is in front / first step
    Settled --> Settled: same place in front / nothing
    Settled --> Settled: another place in front / drop what was ahead, add it
    Settled --> Settled: the same conversation, or another pane of the same split / replace the step
    Settled --> Going: Back or Forward [a step away from here exists] / mark it, ask the window to show it
    Going --> Going: Back or Forward again / mark that one, keep where the move began
    Going --> Settled: the marked place is in front / keep every step
    Going --> Settled: something else is in front / the step becomes that
    Going --> Settled: still where the move began / drop the step
    Going --> Settled: nothing is in front / keep the mark
```

## Event contract

| Question | Answer |
| --- | --- |
| Where events come from | `went` from a button or key. `settled` from the window after each commit that changed the place or the trail. |
| Ordering | Both run on the window's one thread. Several store changes in one click commit together, so a click is one step. |
| A press with nowhere to go | Ignored. The button is disabled and the key does nothing. |
| A place that went away | Stays in the trail and is passed over, because a chat of another workspace, or a tab that is opened again, can return. |
| A chat under another tab | A chat tab is a place by its chat: it exists while the chat does. While the chat is on screen, as the front tab, beside a page, in a list or with an artifact, the step is passed over. It is kept, and counts again when the chat leaves the screen. The first tab of a project without a coordinator shows any of its chats, and is a place by that chat too. |
| A stale result | Nothing is awaited. A place is read from the state at the moment it settles, never from what the move hoped for. |
| Cost | A step is `O(n)` in at most 100 steps. `reach` stops at the first step it can use. |

## Rules checked in every state

`window-trail.test.ts` visits every state of a trail of four steps over four
places, with splits, removed and restored places, and moves that land, are
refused, or land elsewhere.

| Rule | Meaning |
| --- | --- |
| Current is in front | The current step is always the place in front. |
| Bounded, without repeats | At most the limit, and no step equals the one before it. |
| Never to a dead place | A move goes to a place that exists and is not on screen. |
| Never stuck | A button is disabled only when no such place is on its side. |
| Steps survive a move | Going back or forward changes no step when it lands. |
| There and back | After Back, Forward reaches the place the person left. |

The model has no asynchronous part, so an exhaustive walk of the real reducer
stands in for a separate TLA+ model.
