# Desktop columns layout, no side rail, and pane clipping

## User intent

Across window sizes and sidebar or Agents overview states, the desktop window
draws no side rail, keeps every visible column left to right without overlap or
overflow past the viewport edges, covers underlying panes while the Agents
overview is open, aligns titlebar controls on the 24px traffic-lights line,
renders split panes with one non-overlapping header in the titlebar row and no
tab strip, prevents overflowing focus targets from scrolling the pane root, and
closes a split draft pane cleanly.

Showing or hiding the sidebar is one movement: the page beside it, its tabs,
its panes and the sidebar travel together, and nothing appears on the way that
is not there at rest.

Sources, each quoted where a rule below rests on it:

- [Open, split, resize, and close panes](../../../docs/state/services/desktop/workspace/open-split-resize-and-close-panes.md):
  pane clipping, split headers, and closing a draft pane.
- [Fold, reveal, and resize side columns](../../../docs/state/services/desktop/workspace/fold-reveal-and-resize-side-columns.md):
  column ordering, sidebar folding, and overview cover behavior.
- Saurav, 2026-12-25, with a screen recording of the Issues layout: "see how
  there's a UI shift when I toggle sidebar that our header and how just sidebar
  shows up and goes away looks a bit weird".
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/columns.mjs` and `verification/desktop/scripts/lib/columns-held.test.mjs`).

## Observations and assumptions

- Runs in the Chromium desktop-host window against a local gateway and mock
  Codex across 1440x900, 1000x700, and 760x700 viewports.
- In the recording the page took its new width in one frame, over the sidebar;
  the header art, painted behind the page at rest, showed only while its pane
  moved; and the first frame drawn after a click was already about 70% of the
  way.
- The first frame of a change that lays the window out again is the slow one.
  A motion whose clock runs through it is mostly over once anything is drawn.

| Event | What happens | Check |
| --- | --- | --- |
| The sidebar is toggled | Every flight and the sidebar's own transition is held at its start | `flip.test.tsx`, a folding column's own transition |
| The frame that shows the start is drawn | All start on one clock | Same test |
| Something is held still inside a slide that still waits | It waits, and starts, with that slide | `hold-still.test.ts` |
| Toggled again while waiting or moving | The old flights are cancelled, new ones leave from where things are drawn, and the sidebar takes the flights' full time, not the shorter one a browser gives a reversed transition | `flip.test.tsx`, interrupted flights and a folding column's own transition; COLUMNS-002 |
| The page holds no moving pane | Its edge takes or gives the room, so what stands at its left rides that edge and what stands at its right stays | `flip.test.tsx`, a region's edge |
| A pane on the page stays where it is while the page moves | It is kept in its place | `flip.test.tsx`, a pane that stays put |
| Motion is reduced | Nothing is held and everything lands at once | `flip.test.tsx`, a zero-duration shape |

## Requirements

- **COLUMNS-001**: No side rail is drawn, visible columns never overlap or leave the viewport, the Agents overview covers underlying panes, split panes draw one non-overlapping header with no tab strip, and overflowing focus cannot scroll the pane root.
  Required scenarios: desktop-columns-no-overlap-no-rail-pane-clipping-and-chat-layout
- **COLUMNS-002**: In the Issues layout, on Tasks and in a project, showing or hiding the sidebar moves the page from where it was to where it lands with its left edge beside the sidebar's on every frame, its right edge still, its outermost controls never further from or closer to its edges than at rest, and no header art in any frame. Toggled again on its way, the page stays beside the sidebar on every frame.
  Required scenarios: sidebar-and-page-slide-as-one

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/columns-layout.ts` on a
  local world with the Chromium desktop-host window. It replaces
  `verification/desktop/scripts/columns.mjs` and
  `verification/desktop/scripts/lib/columns-held.test.mjs`.
- [x] `eval` Story `verification/eval/desktop/stories/sidebar-slide.ts` on the
  same world.

## Verification

- `verification/eval/desktop/stories/columns-layout.ts`
- `verification/eval/desktop/stories/sidebar-slide.ts`
