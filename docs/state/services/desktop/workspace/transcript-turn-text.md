---
id: desktop-transcript-turn-text
title: Keep every turn's text in one place as the view moves
kind: statechart
status: implemented
summary: What the transcript has shown of a turn and the live view no longer
  lists is kept, cut by bytes against the view; a page is joined only where it
  meets what is known of its turn, and a new history lets the old one go.
parent: desktop-workspace
sourceRevision: "81c1e34ad8fa49bc1effd83bfdc807b2e6b93c07"
sources:
  - src/desktop/workspace/adapters/gateway/earlier-turns.ts
  - src/desktop/workspace/adapters/gateway/gateway-source.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/transcript-turn-text.tla
  config: tla/services/desktop/workspace/transcript-turn-text.cfg
modelCheck:
  sourceRevision: "81c1e34ad8fa49bc1effd83bfdc807b2e6b93c07"
  checker: tlc-1.7.4
  date: 2026-12-05T15:40:29.945Z
  config: tla/services/desktop/workspace/transcript-turn-text.cfg
  modelDigest: fd6ba83368f5f8587dc59e8cd59f3604d82edaae41255d0983f96e6aa0169539
  states: 984
  held:
    - TypeOK
    - Contiguous
    - HeldFinal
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
place ([Show a chat from its newest turn and read older turns as the reader nears them](transcript-paging.md)).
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
  exactly where the view begins. This holds only when the shown text reaches
  the new start; a turn still running may have grown past what was shown, and
  a piece that stops short would leave a hole, so nothing is held and the
  head is read again.
- A head read from the gateway ends where the view starts even on a part's
  edge of a running turn: a page is current text, not text shown earlier.
- A turn the frame does not list, before its first turn or between two it
  lists: kept whole, as it was shown, once it has finished. Text shown of a
  running turn may be stale, so it is let go and read again when drawn.
- A head with no parts left still carries the person's message, so it is kept
  at its turn's start.
- A head held while its turn ran is let go once the view says the turn's
  status changed, so its tool runs are read again as they ended.

A page that lands is admitted by the same rule as a frame's cut: one function
decides what is held, whichever way a turn arrives. A page for a turn the view
does not list that is still running is not held. A page that changes nothing
held, or that names another turn at a place the view lists, is no progress:
the transcript pauses before it asks again.

The fork a whole chat showed belongs to the held turns once the chat outgrows
its view, as it does when the page that reaches the start lands. A view that
lists turn 0 whole but says it is earlier left out only the copied turns: the
fork is read once, by a page before turn 0's start, which is the page the
gateway gives copied turns that did not fit beside the start.

A turn whose tool rows a frame had to cut to fit, and every turn of a frame
that says it left something out, is not taken from that frame: what was held
of it is let go too, and it is read whole. A page that brings a whole turn held already replaces it
when it says something else of it. A place a page could not hold, as a page
cut short says, is given up: it is not asked for again, and the chat says
something was left out.

What was shown is always the held piece joined to the frame before, so a cut
never depends on whether anything was held.

A read for a turn's head asks for the text before the point its known text
starts at. The page is joined only if that point is still where the known text
starts when it lands; otherwise it is dropped, and it is asked for again after a pause: a read
that changes nothing held is no progress, so it is not asked again at once. A
read for a turn not shown at all is cut against the frame it lands in, like
any held text.

A frame from another incarnation of the chat lets the history go, as a refused
read does: what was held is dropped, and pages asked of it are dropped when
they land.

```mermaid
stateDiagram-v2
 [*] --> Shown
 Shown --> Shown: A frame lists less / what it no longer lists is held, cut at its start
 Shown --> Reading: The reader nears the first turn shown / ask before where its known text starts
 Reading --> Shown: Page lands where its turn's text starts / joined, cut against the frame
 Reading --> Shown: Page lands elsewhere or for a history let go / dropped
 Shown --> Shown: Another incarnation or a refusal / history let go
```

## Bounded rule model

Three places, turn 3 the newest, each turn three bytes, its last byte written
when it finishes. The view lists turn 3 alone or turns 1 and 3, so turn 2 sits
between two listed turns, and shows its first turn from a start to an end; the
end only grows past what is known of that turn, as a running turn's does, and
the view can move to any other such frame. A read of a whole turn may find it
finished or still running. One read is in flight at a time, for a place with
nothing known (the whole turn) or a head (the bytes before its known start).
The history is let go once, which stands for a refusal and for another
incarnation alike: both drop what is held and every read in flight. A ghost
records every byte shown since the history was last let go that could have
been kept; two more record a read that landed and added nothing, and a head
page joined over known text. A model state with a broken rule has no next
state, so a broken design stops at its counterexample.

- `Contiguous`: what is known of each turn runs without a hole to its end.
- `HeldFinal`: text held of a turn the view does not list is the finished turn.
- `NothingUnshown`: a byte once shown stays shown until the history is let go.
- `OneHistory`: text held belongs to the incarnation shown now.
- `ReadFills`: a page that lands for the history held, with nothing known of
  its turn changed since it was asked, adds to that turn.
- `OneCopy`: a head page joined never repeats text already known of its turn.

## Model coverage

Disposition: direct model. It covers the cut on every frame move, head pages
meeting the known start, a running first turn growing past what was shown,
reads that find a turn finished or running, turns between listed ones, and the
history being let go. Not modelled, and pinned by unit tests in
`earlier-turns.test.ts` instead: frames not taken (cut rows or a frame that
left something out), places given up, forks, tool rows, and a head let go on
a status change. Layout and the reader's place are `desktop-transcript-paging`.
