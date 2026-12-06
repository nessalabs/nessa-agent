---
id: desktop-transcript-follow
title: Stop following the end only when the reader leaves it
kind: statechart
status: implemented
summary: The stack keeps the scroller's reach between its passes, so content
  getting shorter cannot lower the scroll position on its own. A position that
  changed is then always the reader's move.
parent: desktop-workspace
sourceRevision: "0a5d2a9beaf40a9a48fcaaecc03e08a33cd211e6"
sources:
  - src/desktop/workspace/ui/transcript/transcript.tsx
  - .vendor/nessa_ui/packages/react/src/components/virtual-stack.tsx
  - .vendor/nessa_ui/packages/react/src/lib/virtual-window.ts
  - .vendor/nessa_ui/packages/react/src/lib/virtual-window.test.ts
  - verification/desktop/scripts/stress-steps/longChat.mjs
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/transcript-follow.tla
  config: tla/services/desktop/workspace/transcript-follow.cfg
modelCheck:
  sourceRevision: "0a5d2a9beaf40a9a48fcaaecc03e08a33cd211e6"
  checker: tlc-1.7.4
  date: 2026-12-06T07:54:22.640Z
  config: tla/services/desktop/workspace/transcript-follow.cfg
  modelDigest: e611b473c8e85dcc377e569470cb6bb93ab4860e096a44ddfa42884194d6cda5
  states: 95
  held:
    - TypeOK
    - EndFollowed
    - FollowUntilReader
    - ReaderStays
    - FloorAtEnd
  broke: []
  unchecked: []
---
# Stop following the end only when the reader leaves it

## Why

The stack's pass reads a change of the scroll position since its last pass as
the reader moving, and decides from where the position then is whether they
still follow the end. A browser also lowers the position on its own: when the
content gets shorter, the position is brought down to the shorter end. A row
that was two pixels shorter for a moment, in a chat shorter than two screens,
lowered the position by two pixels; by the time the pass ran the next turn had
arrived, the position was a hundred pixels from the end, and the pass took the
reader to have scrolled up. The chat stopped following and every later turn
arrived below the screen. WebKit delivers the scroll event late enough for
this to happen on every run of the phone file stress; other engines usually
run the pass first.

A position alone cannot say who moved it. Telling the reader's scrolls by
their input was tried first and dropped: a key pressed with focus elsewhere,
find in page, a scrollbar that reports no pointer and a host's own scroll all
move the position with no input the stack can see, and each would have been
pulled back to the end.

## The rule

The browser is not given the chance. The stack draws a floor: an invisible
one-pixel box placed, after every pass, where the scroller's content ends.
It is out of flow and takes no room, but the scroller reaches as far as it.
When a row, or anything after the stack, gets shorter, the scroller still
reaches the floor, so the position stays where it was.

The pass reads the position first. Then it lets the floor go, so the content's
real end shows, and decides as before
([Draw only the turns near the screen and keep the reader's place](transcript-scroll.md)):
a position that changed is the reader's move; otherwise a reader following the
end is shown the end, and anyone else keeps their place. Last, it puts the
floor at the new end. Content that is shorter for good is therefore followed
down by the pass itself, and no space is left after it.

Every change of size reaches a pass: rows through the stack's own watch, what
follows the stack through the transcript's, which asks the stack to settle.
Between a change and its pass the scroller can reach a little past the
content, for at most a frame.

```mermaid
stateDiagram-v2
 [*] --> Following
 Following --> Following: Content grows or gets shorter / pass shows the end
 Following --> Reading: Reader moves away from the end
 Reading --> Following: Reader reaches the end, Return to latest, or the person sends
 Reading --> Reading: Content grows or gets shorter / place kept
```

## Bounded rule model

Content whose end is zero to three units from the start, a floor, and a
position. Events are the reader moving the screen anywhere the scroller
reaches, the content growing, the content getting shorter (staying shorter, or
back at its size before the pass) with the browser lowering the position to
what the scroller still reaches, the host asking to follow, and the pass. A
ghost records where the reader stopped and whether they left the end. The
rules: settled and following, the end is shown (`EndFollowed`); settled and
not following, the reader left the end themselves (`FollowUntilReader`);
settled, a reader who left is where they stopped (`ReaderStays`); settled, the
floor is at the content's end (`FloorAtEnd`). Rows, measuring and drawing are
left to `desktop-transcript-scroll`.

## Model coverage

Disposition: direct model. The bounded model covers the exact owner and event ordering described here; the finite analysis bound is not a product capacity or liveness promise.
