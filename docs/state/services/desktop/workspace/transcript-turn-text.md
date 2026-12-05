---
id: desktop-transcript-turn-text
title: Keep every turn's text in one place as the view moves
kind: statechart
status: implemented
summary: What the transcript has shown of a turn and the live view no longer
  lists is kept, cut by bytes against the view; a page is joined only where it
  meets what is known of its turn, and a new history lets the old one go.
parent: desktop-workspace
sourceRevision: "1c73b1bbb6128edaa22d63b3a766679a99126c2b"
sources:
  - src/desktop/workspace/adapters/gateway/earlier-turns.ts
  - src/desktop/workspace/adapters/gateway/gateway-source.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/transcript-turn-text.tla
  config: tla/services/desktop/workspace/transcript-turn-text.cfg
modelCheck:
  sourceRevision: "1c73b1bbb6128edaa22d63b3a766679a99126c2b"
  checker: tlc-1.7.4
  date: 2026-12-05T13:58:27.087Z
  config: tla/services/desktop/workspace/transcript-turn-text.cfg
  modelDigest: e35a080df6fc62091f9bee37f3025214d00437b5a1aebabf83321d7d55eaa470
  states: 387
  held:
    - TypeOK
    - Contiguous
    - NothingUnshown
    - OneHistory
    - ReadFills
    - OneCopy
  broke: []
  unchecked: []
---
# Keep every turn's text in one place as the view moves

## Why

A long chat is drawn from two sources: the live view, which lists the newest
turns and can start partway through its first one, and turns read earlier by
place ([Lay out the whole chat and read its turns where the reader is](transcript-paging.md)).
They used to be joined by rules for each way the view could move. A view whose
start moved forward inside a turn, with nothing read of that turn yet, threw
away the text between the two starts. A head read landing after that joined
across the hole. Turns between two turns the view lists were read and
dropped, and the read was asked again at once. A view from another incarnation
of the chat kept the old history's turns.

## The rule

Every byte the transcript has shown of a turn has one owner. While the view
lists it, the view owns it. When a frame stops listing it, the text moves to
the turns held, cut by bytes against the new frame:

- A turn the new frame lists whole: nothing is held for it.
- The frame's first turn, when it starts partway: what was shown before the
  frame's start is held, from wherever it started, so the held piece ends
  exactly where the view begins.
- A turn the frame does not list, before its first turn or between two it
  lists: kept whole, as it was shown.

What was shown is always the held piece joined to the frame before, so a cut
never depends on whether anything was held.

A read for a turn's head asks for the text before the point its known text
starts at. The page is joined only if that point is still where the known text
starts when it lands; otherwise it is dropped, and the stand-in asks again. A
read for a turn not shown at all is cut against the frame it lands in, like
any held text.

A frame from another incarnation of the chat lets the history go, as a refused
read does: what was held is dropped, and pages asked of it are dropped when
they land.

```mermaid
stateDiagram-v2
 [*] --> Shown
 Shown --> Shown: A frame lists less / what it no longer lists is held, cut at its start
 Shown --> Reading: A stand-in or head is drawn / ask before where its known text starts
 Reading --> Shown: Page lands where its turn's text starts / joined, cut against the frame
 Reading --> Shown: Page lands elsewhere or for a history let go / dropped
 Shown --> Shown: Another incarnation or a refusal / history let go
```

## Bounded rule model

Three places, turn 3 the newest, each turn two bytes. The view lists turn 3
alone or turns 1 and 3, so turn 2 sits between two listed turns, and starts
its first turn at byte 0 or 1; it can move to any other such frame. One read is in flight at a time, for a place with
nothing known (the whole turn) or a head (the bytes before its known start).
The history changes once, by a refusal or by another incarnation. A ghost
records every byte shown since the history was last let go; two more record a
read that landed and added nothing, and a head page joined over known text.

- `Contiguous`: what is known of each turn runs without a hole to its end.
- `NothingUnshown`: a byte once shown stays shown until the history is let go.
- `OneHistory`: text held belongs to the incarnation shown now.
- `ReadFills`: a page that lands for the history held, with nothing known of
  its turn changed since it was asked, adds to that turn.
- `OneCopy`: a head page joined never repeats text already known of its turn.

## Model coverage

Disposition: direct model. It covers the cut on every frame move, head pages
meeting the known start, turns between listed ones, and the history change.
Layout and the reader's place are `desktop-transcript-paging`.
