---
id: desktop-transcript-scroll
title: Draw only the turns near the screen and keep the reader's place
kind: statechart
status: implemented
summary: The transcript draws the turns near the screen inside a VirtualStack
  that measures them, keeps what the reader sees in place as rows change above
  it, follows the end while the reader stays there, and keeps focus drawn.
parent: desktop-workspace
sourceRevision: "719dfce93892e09dcb95e86a060b6d2f42c8f3cc"
sources:
  - src/desktop/workspace/ui/transcript/transcript.tsx
  - src/desktop/workspace/ui/transcript/transcript.test.tsx
  - src/desktop/workspace/ui/transcript/tool-disclosure.ts
  - .vendor/nessa_ui/packages/react/src/components/virtual-stack.tsx
  - .vendor/nessa_ui/packages/react/src/lib/virtual-window.ts
  - .vendor/nessa_ui/packages/react/src/lib/virtual-window.test.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/transcript-window.tla
  config: tla/services/desktop/workspace/transcript-window.cfg
modelCheck:
  sourceRevision: "719dfce93892e09dcb95e86a060b6d2f42c8f3cc"
  checker: tlc-1.7.4
  date: 2026-12-03T18:26:34.481Z
  config: tla/services/desktop/workspace/transcript-window.cfg
  modelDigest: 95413b893f8055a495c7b3d75a903d14c785f30b9f52792bce66ab73ac90b720
  states: 1152
  held:
    - TypeOK
    - PlaceHeld
    - EndFollowed
    - ScreenDrawn
    - MeasuredDrawn
    - FocusDrawn
    - OnlyNeeded
  broke: []
  unchecked: []
---
# Draw only the turns near the screen and keep the reader's place

A chat can have any number of turns, so the transcript cannot keep every one in the page. It hands its messages to nessa_ui's `VirtualStack`, which draws the rows within one screen of what is shown and stands in for the rest with spacers of their measured (or estimated) height. One layout pass owns where the screen is and what is drawn. It runs after every render, when a drawn row changes size, when the scroller resizes, and on every scroll, and it repeats until it draws nothing new:

1. Measure the drawn rows. Their stand-ins take the new heights at once.
2. Decide where the screen goes. A reader who moved since the last pass is never pulled back: where they stopped decides whether they now follow the end (within 24 pixels of it), and what they see becomes the anchor. Otherwise a reader following the end keeps it shown, unless a tool disclosure is holding the end still. Anyone else gets the anchor's row put back where it was on screen.
3. Choose the rows that position needs, with slack so a small scroll does not redraw.

The anchor is a row and an edge: a row is held by its top, so it can grow downward (a reply streaming, a tool opening) without moving. While earlier turns are being read in, the first row is held by its bottom, because its own earlier part may arrive above what is shown. The anchor is taken again only when a pass settles, so a change is always held against what the reader last saw. Rows under a selection (up to 400) or holding focus stay drawn wherever the reader scrolls.

A row the stack stops drawing is unmounted, so state held inside it would go with it. Two kinds of state therefore live outside the row. What the reader chose in a turn (a tool run opened, the call card and tab picked in it, the retry details shown) is kept by the stack, by the turn's key, through nessa_ui's `useKeptState`, for as long as the turn is listed; scrolled back, the row draws as the reader left it. An MCP app's frame holds its own page, which no store can keep, so a turn that draws one is passed to the stack's `keep` and stays drawn wherever the reader scrolls. The kept choices are not part of the bounded model below: they change only on the reader's input and are read when a row mounts, so they never race the layout pass.

The stack is the only thing that moves the scroller apart from the reader: it turns off the browser's own scroll anchoring inside it (`overflow-anchor: none`), which would otherwise shift the scroller under a growing row and read as the reader moving. Return to latest asks the stack to follow the end; the disclosure hold asks it to recheck from where the reader is.

```mermaid
stateDiagram-v2
 [*] --> Following
 Following --> Following: Rows grow or arrive / pass shows the end
 Following --> Reading: Reader stops away from the end / anchor what they see
 Reading --> Following: Reader stops within 24 px of the end, or Return to latest
 Reading --> Reading: Rows grow, are measured or arrive above / pass puts the anchor back
 Reading --> LoadingEarlier: Top of the first turn reached with earlier turns / hold the first row by its bottom
 LoadingEarlier --> Reading: Page lands and settles / anchor by top again
```

## Bounded rule model

Three items, each one or two units tall with a screen one unit high, explore scrolling, a read of earlier turns that grows the first shown item at its top, a drawn item growing at its bottom, focus and blur, and the layout pass. Events are serialized with layout passes, as React runs its layout effects before the next event. A ghost variable records the point of content the reader had at the top of the screen when they scrolled. The rules: when settled and not following, that point is still at the top (`PlaceHeld`); when following, the end is shown (`EndFollowed`); everything on screen is drawn (`ScreenDrawn`) at its measured size (`MeasuredDrawn`); the focused item stays drawn (`FocusDrawn`); and nothing else is drawn (`OnlyNeeded`). The model checks design safety, not the implementation; the implementation's pass (`settleWindow`) replays these rules in a 300-seed property test (`virtual-window.test.ts`) against a simulated screen with pages, measures, growth and scrolling in random order, and nessa_ui's Virtual Stack story checks them in Chromium.

## Model coverage

Disposition: direct model. The bounded model covers the exact owner and event ordering described here; the finite analysis bound is not a product capacity or liveness promise.
