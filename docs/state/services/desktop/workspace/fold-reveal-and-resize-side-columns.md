---
id: "desktop-workspace-fold-reveal-and-resize-side-columns"
title: "fold, reveal, and resize side columns"
kind: "statechart"
status: "implemented"
summary: "Side columns can be resized or folded to make room for the workspace."
parent: "desktop-workspace"
sources:
  - "src/desktop/workspace/application/usecases/navigation.ts"
  - "src/desktop/workspace/model/window-fit.ts"
  - "src/desktop/workspace/adapters/dom/window-width.ts"
  - "src/desktop/model/edge-peek.ts"
  - "src/desktop/adapters/use-edge-peek.ts"
  - "src/desktop/ui/resize-edge.tsx"
  - "src/desktop/workspace/application/usecases/navigation.test.ts"
  - "src/desktop/model/edge-peek.test.ts"
  - "src/desktop/adapters/use-edge-peek.test.tsx"
  - src/desktop/model/side-column.ts
  - src/desktop/model/side-column.test.ts
  - src/desktop/ui/cover.ts
  - src/desktop/split-panes/adapters/dom/flip.tsx
  - src/desktop/adapters/hold-still.ts
  - src/desktop/adapters/motion-preference.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/fold-reveal-and-resize-side-columns.tla
  config: tla/services/desktop/workspace/fold-reveal-and-resize-side-columns.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-11-03T03:27:50.503Z
  config: tla/services/desktop/workspace/fold-reveal-and-resize-side-columns.cfg
  modelDigest: ea4c22a8c63c903096bf7ac642eddf5b41d97d50e59611b4c4d1bb9af1ce2b7e
  states: 14
  held:
    - HiddenStaysHidden
    - FitPreservesChoice
    - ManualChoiceImmediate
    - RoomRestores
  broke: []
  unchecked: []
---
# fold, reveal, and resize side columns

Side columns can be resized or folded to make room for the workspace. Reveal brings a folded column back into view without permanently changing the layout.

At the left edge, a temporary overlay can show the column. Leaving it starts a short delay before it hides. Keyboard controls and available screen width also affect which columns can remain open.

```mermaid
stateDiagram-v2
    [*] --> Hidden
    Hidden --> RevealPending: enter [not pressed]
    RevealPending --> Hidden: leave or press
    RevealPending --> Shown: reveal-due [still pending]
    Shown --> HidePending: leave [not pressed]
    HidePending --> Shown: enter or press
    HidePending --> Hidden: hide-due [still pending]
    Shown --> HandoffPending: dock
    HidePending --> HandoffPending: dock
    HandoffPending --> Hidden: handoff-due / handedOff
    Shown --> Hidden: dismiss
    HidePending --> Hidden: dismiss
    HandoffPending --> Hidden: dismiss
    note right of Shown
        Visibility/timer projection of stepEdgePeek.
        Press cancels reveal/hide but preserves handoff.
        While pressed enter/leave only record inside.
        Release or blur reevaluates inside/outside.
        Stale timer events are ignored.
    end note
```

## What moves with a fold

The sidebar, the page beside it, its tabs and its panes move as one. In the
Issues layout the panes stand on a page with its own surface (a `region`): it
travels and resizes like a pane, and a pane on it moves only by its own
difference, so the surface's edge and the pane's stay together. A page with no
moving pane, and the row of tabs, give or take the room at their own edge
instead, so nothing in them jumps. The frame that
lays the window out again is slow, so every part waits at its start until that
frame is drawn, and then all start on one clock.

```mermaid
sequenceDiagram
    participant Person
    participant Layout as Workspace layout
    participant Flip as FlipScope
    participant Parts as Sidebar, page, tabs, panes
    Person->>Layout: ⌘B
    Layout->>Flip: open columns change
    Flip->>Parts: put each back where it was, clock held
    Note over Parts: the slow frame is drawn, showing no change
    Flip->>Parts: start every clock together
    Parts-->>Person: one slide, from the old place to the new
```

## A fold under a cover

The Agents overview and the New channel flow are covers (`ui/cover.ts`): drawn
over the session list and the panes, which stay laid out and painted under
them. A fold slides the cover with the sidebar's edge, so what it covers must
slide with it. Before, the FLIP left anything inert where it landed, and the
covered list stood uncovered beside the sliding cover for the whole fold.
Now a region a cover hides is marked `data-under-cover` as well as inert, and
only an inert region that is not covered (a column folded away) is left
where it lands. Columns and panes also play one sampled curve, so a column's
edge and a pane's edge agree on every frame.

```mermaid
sequenceDiagram
    participant Person
    participant Layout as Workspace layout
    participant Flip as FlipScope
    participant Cover as Overview layer (data-cover)
    participant Hidden as List and panes (data-under-cover)
    Person->>Layout: ⌘B
    Layout->>Flip: shape changes (drawer)
    Flip->>Flip: measure before and after
    Flip->>Cover: slide from the old edge
    Flip->>Hidden: slide by the same shift, on the same sampled curve
    Note over Cover,Hidden: every frame: each moving part starts inside the cover
```

The see-through sampler (`verification/desktop/scripts/lib/see-through.mjs`)
checks this on every frame in `covers.mjs` and the stress step `seeThrough`.
The same sampler holds the motion setting to starting no motion: the setting
is applied through `withoutStartingMotion`, which finishes the entrances the
change itself restarted. Its every arrangement of four animations is checked
in `motion-preference.test.ts`.

## No sideways swipe

A two-finger sideways swipe moves no side column and not the right panel:
they fold and open from their buttons, their keys, or an edge's drag. A swipe
over the chat is left to whatever scrolls sideways under it (a wide table, a
code block); one over a session row does nothing, since rows take no swipe
(Archive and Delete are on hover and in the row's menu). The swipe
that once folded and opened the sidebar and the session list was taken out
until it can be made to feel right; the conversation stress step `swipe`
checks that nothing moves.

## Layout observer orderings (#693)

| Ordering | Result | Regression |
| --- | --- | --- |
| A column title mounts | Read the laid-out widths once, before the first paint, when the row has a width, and commit that placement. An empty box waits. The first real width is still the opening read. The observer's frame is for a later change. | `column-header.test.tsx`, fitting row before paint |
| Column title widths arrive during ResizeObserver delivery | Record widths without changing DOM. One animation-frame callback commits the latest placement before the next paint. | `column-header.test.tsx`, latest-width delivery |
| Several width reports arrive before that frame | Use the newest measurements with one pending frame. | Same test, `width.test.tsx` |
| Overview layer crosses its width threshold | Commit the arrangement outside observer delivery. Focus follows the resulting layout commit. | `width.test.tsx`, overview narrowing regression |
| An observed header or layer unmounts with a frame pending | Disconnect its observer and cancel the frame. | Header and width cleanup assertions |
| A late page error remains at close | Its console result keeps the actual engine and selected layout, so the engine summary also fails. | Scripted WebKit observer revert probe |

## Further reading

[Source](../../../../../src/desktop/workspace/application/usecases/navigation.ts) · [Related source](../../../../../src/desktop/workspace/model/window-fit.ts) · [Related tests](../../../../../src/desktop/workspace/application/usecases/navigation.test.ts)

## Model coverage

Disposition: direct model. The bounded rule model section names this owner, its guarded transitions and the finite design checked. Pure value parsing and geometry stay with the linked source contracts. No claim is made that a checked design is an implementation proof.

The source owner and regression intent were traced at `77a6b620af4d94b234294f6d273fd74b3dfb44c7`; older page checkpoints are retained where the wider journey was only partially re-reviewed. No browser or application-test execution is claimed.

## Bounded rule model

The SideColumn owner is shared by workspace columns and Settings sidebar. User choice and automatic folding are separate facts: a fit never changes chosen visibility, room restores only a chosen-open column, and a manual show clears folding immediately until the next geometry fit. A page (Places, Shared with you) is fitted apart from Tasks, as the sidebar beside one page, and a trip to a page refits Tasks only when its room or pane count changed, or the stored sidebar is not as Tasks left it ([Places screen](places-screen.md)). Dragging beyond the snap threshold is modeled as another Choose event; exact widths, the 40-pixel threshold and sidebar-before-list fitting are geometry contracts tested in window-fit and side-column suites. The model checks design safety, not the implementation. It asserts no liveness and abstracts transport timing into nondeterministic completion order. Regression sources are evidence of intended behavior; this documentation change does not claim their execution.
