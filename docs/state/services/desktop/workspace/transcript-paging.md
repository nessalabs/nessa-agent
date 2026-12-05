---
id: desktop-transcript-paging
title: Lay out the whole chat and read its turns where the reader is
kind: statechart
status: proposed
summary: The transcript lays out every turn of a chat from the first read,
  stands in for turns not read yet at an estimated height, reads the turns the
  screen reaches in any order, and keeps the reader's place as stand-ins turn
  into turns.
parent: desktop-workspace
sources:
  - src/desktop/workspace/ui/transcript/transcript.tsx
  - src/desktop/workspace/adapters/gateway/earlier-turns.ts
  - src/desktop/workspace/adapters/gateway/gateway-source.ts
  - crates/nessa-projection/src/projection.rs
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/transcript-paging.tla
  config: tla/services/desktop/workspace/transcript-paging.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-05T08:06:08.884Z
  config: tla/services/desktop/workspace/transcript-paging.cfg
  modelDigest: c9c5f329881cd5c4360b3e4546b7a2f5181f48cbfb52428504c1f5c8b07a6401
  states: 735
  held:
    - TypeOK
    - PlaceHeld
    - EndFollowed
    - StaleDropped
  broke: []
  unchecked: []
---
# Lay out the whole chat and read its turns where the reader is

## Why

A chat's view lists only its newest turns. Before this, the transcript's
scroll area covered only the turns already read, and the next older page was
asked for only when the reader came within 1,200 px of the top. A reader
scrolling back kept reaching the real top of the scroller: the title and a
Loading line showed, a page of about ten turns landed above, and the scroller
moved under them. In a 1,000-turn chat that happened 48 times on the way to
turn 1, and the scrollbar thumb shrank with every page, so the chat felt
endless. Each page took the gateway about 50 ms; the rest of the wait was the
reader having to come near the top again.

## The rule

Every turn of the chat has a place in the layout from the first read. The view
says how many turns come before its first (`turnsBefore`), and each turn not
read yet is a stand-in row at the height a turn is estimated to have. The
scroller's height is the whole chat's, the title is only at the true top, and
the scrollbar means what it shows.

The rows the stack draws are the ones near the screen. A stand-in that is
drawn asks for its turn. The reads are one at a time per chat. Each asks for
the turns nearest the end of the stretch of stand-ins drawn (`beforeTurn`),
going back no further than the turn held before them (`afterTurn`), and fills
one frame. When it lands, its turns replace their stand-ins, and the drawn
stand-ins left ask again. A turn the view started partway through keeps a
stand-in for its unread head, read by its point as before.

The window owns where the reader is (`desktop-transcript-scroll`). A stand-in
and the turn that replaces it are one group: when the anchored row leaves, the
first row of its group takes its place and starts where it started, so a
reader looking at a stand-in sees the turn's start come in there. Rows that
replace stand-ins above the reader move the screen by their real heights, as
any row measured above does. The partial turn's body is held by its bottom
while its head is unread, as the first row was while a page was read.

Every read is tagged with the history it was asked of. The history is let go
when the gateway refuses a read (another history now) or when the view lists
every turn. A page that comes back for a history let go is dropped.

Two buttons move the reader: Jump to Latest, and Back to the Top, which shows
once the reader is several screens from the start and moving up. Either lands
first and then lets the window hold it. A trackpad's momentum keeps sending
wheel events after a fling. Wheel events that run on from a stream already
going when the button was pressed are not the reader taking the scroll back;
the first one after a pause of 100 ms is.

```mermaid
stateDiagram-v2
 [*] --> Laid
 Laid --> Asking: A stand-in is drawn / ask for the turns nearest the drawn stretch's end
 Asking --> Laid: Page lands for the history held / stand-ins become turns, the group holds the place
 Asking --> Laid: Page lands for a history let go / dropped
 Laid --> Laid: History let go / turns before the view are stand-ins again, the place is taken anew
```

## Bounded rule model

Three turns, oldest first, on a screen one unit tall. Turn 3 is the view's
turn and starts partway: its head is one unit to read. Turns 1 and 2 start as
stand-ins one unit tall; read, turn 1 is two units and turn 2 one, so a page
can bring a turn taller than its stand-in above the reader. Events are the
reader scrolling anywhere (a jump to the start or the end is a scroll), asking
for any set of the stand-ins drawn (on screen or within a screen of it) with
one read in flight, the page landing, the history being let go once, and the
layout pass. A ghost records the point of content the reader had at the top
of the screen when they scrolled: inside a turn's body it counts from that
body's own text, inside a stand-in from the turn's start. A reply growing,
measuring and drawing are left to `desktop-transcript-scroll`, which models
them, so this model stays inside the checker's state budget.

- `PlaceHeld`: settled and away from the end, that point is still at the top
  of the screen, through stand-ins becoming turns of another height, several
  in one page, and the head joining the partial turn.
- `EndFollowed`: settled and following the end, the end is shown.
- `StaleDropped`: every turn read belongs to the history held now.

The partial turn is held by its bottom only while its head is being read, so
a reply streaming into that same turn during that read moves the reader by
what it adds. That turn is longer than a frame, and its head is read only
when the reader is at its top, far from where it streams; this is a known
limit, not modeled. Stand-ins replaced by shorter turns are outside the model: every turn is at
least as tall as the estimate, so the end never moves up past the reader.
The real stack clamps there, as it does for any row that shrinks.

## Model coverage

Disposition: direct model. It covers the anchor's group rule, the partial
turn's bottom edge, the follow rule and the history tag on reads. Drawing,
measuring and focus are covered by `desktop-transcript-scroll`.
