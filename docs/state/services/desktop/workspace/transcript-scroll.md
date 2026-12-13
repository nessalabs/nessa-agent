---
id: desktop-transcript-scroll
title: Draw only the turns near the screen and keep the reader's place
kind: statechart
status: implemented
summary: The transcript draws the turns near the screen inside a VirtualStack
  that measures them, keeps what the reader sees in place as rows change above
  it, follows the end while the reader stays there, and keeps focus drawn.
parent: desktop-workspace
sourceRevision: "a56fcd9f694610fb8542e7caffa4d401fe975e30"
sources:
  - src/desktop/workspace/ui/transcript/transcript.tsx
  - src/desktop/workspace/ui/transcript/transcript.test.tsx
  - src/desktop/workspace/ui/transcript/tool-disclosure.ts
  - .vendor/nessa_ui/packages/react/src/components/virtual-stack.tsx
  - .vendor/nessa_ui/packages/react/src/lib/virtual-window.ts
  - .vendor/nessa_ui/packages/react/src/lib/virtual-window.test.ts
  - .vendor/nessa_ui/packages/react/src/lib/size-holders.ts
  - .vendor/nessa_ui/packages/react/src/lib/size-holders.test.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/transcript-window.tla
  config: tla/services/desktop/workspace/transcript-window.cfg
modelCheck:
  sourceRevision: "a56fcd9f694610fb8542e7caffa4d401fe975e30"
  checker: tlc-1.7.4
  date: 2026-12-04T04:50:11.839Z
  config: tla/services/desktop/workspace/transcript-window.cfg
  modelDigest: 9b369e64cd1e20909cc4d6598a0c4ffeada54d77452ef8e6e72588ce12a9fb0b
  states: 1216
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
2. Decide where the screen goes. A reader who moved since the last pass is never pulled back: where they stopped decides whether they now follow the end (within 24 pixels of it), and what they see becomes the anchor. Otherwise a reader following the end keeps it shown. While a tool disclosure holds the end still, the reader's place is held instead, exactly as for a reader away from the end: rows that change size above it (a row drawn ahead and measured, earlier turns arriving) move it with them, so the clicked header stays where it was. Anyone else gets the anchor's row put back where it was on screen.
3. Choose the rows that position needs, with slack so a small scroll does not redraw.

The anchor is a row and an edge: a row is held by its top, so it can grow downward (a reply streaming, a tool opening) without moving. While a turn's head is being read in, that turn's reply is held by its bottom, because its own earlier part may arrive above what is shown. How older turns are read and join above is [Show a chat from its newest turn and read older turns as the reader nears them](transcript-paging.md). The anchor is taken again only when a pass settles, so a change is always held against what the reader last saw. Rows under a selection (up to 400) or holding focus stay drawn wherever the reader scrolls.

A row the stack stops drawing is unmounted, so state held inside it would go with it. Two kinds of state therefore live outside the row. What the reader chose in a turn (a tool run opened, the call card and tab picked in it, the retry details shown) is kept by the stack, by the turn's key, through nessa_ui's `useKeptState`, for as long as the turn is listed; scrolled back, the row draws as the reader left it. An MCP app's frame holds its own page, which no store can keep, so a turn that draws one is passed to the stack's `keep` and stays drawn wherever the reader scrolls. The kept choices are not part of the bounded model below: they change only on the reader's input and are read when a row mounts, so they never race the layout pass.

The stack is the only thing that moves the scroller apart from the reader: it turns off the browser's own scroll anchoring inside it (`overflow-anchor: none`), which would otherwise shift the scroller under a growing row and read as the reader moving. It also keeps the scroller's reach between passes, so content getting shorter cannot lower the position either ([Stop following the end only when the reader leaves it](transcript-follow.md)). Return to latest asks the stack to follow the end, and so does the person sending a message from this window (a message new to the outbox), as in any chat; the disclosure hold asks it to recheck from where the reader is.

Nothing watches a box that holds the turns. The stack's pass runs inside its rows' resize report and resizes the stack, its holder and the stand-ins; a watched box above those rows changing then is one the browser must report again in the same frame, which WebKit reports as a ResizeObserver loop. So the stack follows its drawn rows and the scroller, and the scroller only by its border box, which a classic scrollbar coming or going leaves alone. The transcript's Jump to Latest learns of the turns' size from the stack's `onLayout`, after each pass that settles, and reads layout there without changing it. It watches only the scroller (by its border box) and the turns' siblings (the live row, a card), and its own pass for them runs in the next frame, never inside the observer's callback. Rows measured at one width are forgotten when the stack's width changes, so a narrower pane does not lay out with the old heights.

The transcript keeps each chat's measured heights after it closes, so opening the chat again lays every row out at its real height at once. One chat can be drawn twice at two widths, in its pane and in the chat beside an open document, and both are handed the same kept heights. Only one mounted stack writes them: the first to commit holds them, and its passes write them. A stack that finds them held reads nothing more from them and measures into heights of its own for as long as it is mounted, so no kept heights are written at two widths (TRANSCRIPT-002). A pass writes only the heights its stack's last commit held, never ones a render that may be thrown away chose. `size-holders.test.ts` replays every interleaving of renders, commits, passes and unmounts of three stacks over two kept stores and checks that each pass writes only what its stack holds.

```mermaid
stateDiagram-v2
 [*] --> Following
 Following --> Following: Rows grow or arrive / pass shows the end
 Following --> Reading: Reader stops away from the end / anchor what they see
 Following --> Held: A tool disclosure opens / hold the place, not the end
 Held --> Held: Rows change size / pass puts the anchor back
 Held --> Following: Disclosure motion ends at the end
 Held --> Reading: Disclosure motion ends away from the end
 Reading --> Following: Reader stops within 24 px of the end, Return to latest, or the person sends a message
 Reading --> Reading: Rows grow, are measured or arrive above / pass puts the anchor back
 Reading --> LoadingEarlier: A turn's head is read / hold its reply by its bottom
 LoadingEarlier --> Reading: Page lands and settles / anchor by top again
```

## Bounded rule model

Three items, each one or two units tall with a screen one unit high, explore scrolling, a read of earlier turns that grows the first shown item at its top, a drawn item growing at its bottom, focus and blur, a host hold of the end (a tool disclosure) and its release, and the layout pass. Events are serialized with layout passes, as React runs its layout effects before the next event. A ghost variable records the point of content the reader had at the top of the screen when they scrolled. The rules: when settled and not following, or while the end is held, that point is still at the top (`PlaceHeld`); when following an end nothing holds, the end is shown (`EndFollowed`); everything on screen is drawn (`ScreenDrawn`) at its measured size (`MeasuredDrawn`); the focused item stays drawn (`FocusDrawn`); and nothing else is drawn (`OnlyNeeded`). The model checks design safety, not the implementation; the implementation's pass (`settleWindow`) replays these rules in a 300-seed property test (`virtual-window.test.ts`) against a simulated screen with pages, measures, growth, scrolling and holds of the end in random order, and nessa_ui's Virtual Stack story checks them in Chromium.

## Model coverage

Disposition: direct model. The bounded model covers the exact owner and event ordering described here; the finite analysis bound is not a product capacity or liveness promise.
