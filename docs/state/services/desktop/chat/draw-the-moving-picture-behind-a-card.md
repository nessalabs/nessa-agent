---
id: desktop-chat-moving-picture
title: Draw the moving picture behind a card
kind: statechart
status: implemented
summary: Rain moves behind a weather card and clouds behind a flight. The picture
  has a drawing surface only while its card is on screen.
parent: desktop-chat
sources:
  - design/features/agents/chat-views.md
  - src/conversation/model/moving-picture.ts
  - src/conversation/ui/run-picture.ts
  - src/conversation/ui/webgl-canvas.ts
  - src/conversation/ui/moving-picture.tsx
  - src/conversation/ui/use-on-screen.ts
  - src/conversation/ui/use-less-motion.ts
diagramLinks: {}
---

# Draw the moving picture behind a card

A chat can hold many cards, and a browser allows about 16 WebGL surfaces before
it takes the oldest away. So a card has one only while it is seen.

```mermaid
stateDiagram-v2
    [*] --> Plain
    Plain --> Moving: on screen / open a surface, start the loop
    Plain --> Still: on screen, less motion asked for / open a surface, draw once
    Plain --> Refused: on screen, no surface or no program
    Moving --> Still: less motion asked for / stop the loop, draw the end of the move
    Still --> Moving: motion allowed again / start the loop
    Still --> Still: another hour, or another size / draw once
    Moving --> Refused: the browser took the surface / free it, stop the loop
    Still --> Refused: the browser took the surface / free it
    Moving --> Plain: off screen, window hidden or card gone / free it, stop the loop
    Still --> Plain: off screen, window hidden or card gone / free it
    Refused --> Plain: off screen
```

- Under the picture is a plain gradient of the same colours. `Plain` and `Refused`
  show it, so nothing is ever blank.
- A refusal is tried again only when the card comes on screen again.
- It draws at most 24 times a second, with at most two pixels for each point.
- What the picture shows, such as how hard it rains, is worked out from the card's
  facts. The picture holds no fact of its own.

## Who owns what

| Fact | Owner |
|---|---|
| The weather and the flight | The agent, in the chat's record |
| Which hour is now, how far a flight is, whether a card is over | Worked out in `src/conversation/model` from those facts and the clock |
| Which hour the person picked | The card, for this version of it |
| Whether to move less | The person's choice in Settings, which the main window and the panel publish as `data-motion`. A window that does not goes by the computer's |
| Whether a picture has a surface and moves | `src/conversation/model/moving-picture.ts` |

## How it is checked

`run-picture.test.ts` plays every order of six events out of eight against a
pretend browser: at most one surface and one loop, none off screen, no drawing on
a surface that is gone, and a still picture that shows the newest facts.

`moving-picture.test.tsx` plays the same with the real card part and a pretend
WebGL: a surface comes and goes with the screen, less motion stops the loop, and a
lost surface is not asked for again until the card comes back.

Not checked: battery use on a Mac, a picture in WebKit where the test machine has no
WebGL, and whether the hidden panel there reports
itself as hidden.
