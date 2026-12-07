---
id: desktop-transcript-paging
title: Show a chat from its newest turn and read older turns as the reader nears them
kind: statechart
status: implemented
summary: The transcript shows the newest turns of a chat without a gap and reads
  the next older ones when the reader comes within a screen of the first turn
  shown, keeping the reader's place as they join above.
parent: desktop-workspace
sourceRevision: "a17341916f938bc88630b5657b01f841d7c814c1"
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
  sourceRevision: "a17341916f938bc88630b5657b01f841d7c814c1"
  checker: tlc-1.7.4
  date: 2026-12-07T01:28:04.799Z
  config: tla/services/desktop/workspace/transcript-paging.cfg
  modelDigest: 078e28ea853f92ad158ae21297b81733d56ad29aeb46b6cf996db2a4d9dc24b6
  states: 177
  held:
    - TypeOK
    - PlaceHeld
    - EndFollowed
    - StaleDropped
    - NoGapShown
    - TopAsks
  broke: []
  unchecked: []
---
# Show a chat from its newest turn and read older turns as the reader nears them

## Why

A chat's view lists only its newest turns. The transcript used to lay out the
whole chat from the first read, with a stand-in at an estimated height for
every turn not read yet. The estimates were never exact, so each stand-in that
became its turn moved the content under the reader by the difference, and the
window had to put it back without the reader seeing. Most scrolling faults in
long chats came from that correction, and WebKit, which lowers the position on
its own when the content gets shorter, made it harder.

Most chat apps page from the newest end instead: what is shown is real, and
older turns join above it as the reader nears them. Nothing is estimated, so
nothing needs correcting.

## The rule

Each turn the gateway sends names its place in the history (`turn`, its index
in the append-only list of invocations), so every place before the view's
first turn, and any between two it lists, is a turn not read yet. A turn the
view starts partway through has an unread head.

What is shown runs from the newest turn back to the newest place not read yet,
and stops there. A turn held from an earlier frame but older than a place not
read yet is not shown until that place is read, so the transcript never shows
a gap. The heading shows only once nothing older is left to read.

When the reader comes within a screen of the first turn shown, the newest
unread place is asked for. The reads are one at a time per chat: each asks for
the turns before the one after it (`beforeTurn`), going back no further than
the first place of that unread stretch (`fromTurn`), and fills one frame. When
a page lands, its turns join above what is shown, and the window holds the
reader's place by the turn at the top of the screen, as it does for any row
measured above the reader (`desktop-transcript-scroll`). The next read is asked
for in the same way, so a reader moving up keeps finding turns there. A read
that fails is asked again two seconds on. The partial turn's head joins its
reply at the top, so the reply is held by its bottom while its head is read
(`growsUp`).

As the view moves on, nothing already shown is let go: what the frame before
showed and this one does not list is kept, cut by bytes against the new frame,
and a page joins only where it meets what is known of its turn
([Keep every turn's text in one place as the view moves](transcript-turn-text.md)).

Every read is tagged with the history it was asked of. The history is let go
when the gateway refuses a read for the history still on screen, when the
view lists every turn, when a view of another incarnation arrives, when a
page names another turn at a place the view lists, and when the chat is
removed or the client finds itself ahead of the gateway and starts over.

| Event order | What the window shows |
| --- | --- |
| Replacement history arrives before the old read answers | The old page or refusal is dropped. The replacement's unread turns can be read. |
| The gateway refuses the read before the replacement history arrives | The old history's unread turns are marked omitted. The replacement starts with its own unread turns available to read. |

Jump to Latest lands first and then lets the window hold it. A trackpad's
momentum keeps sending wheel events after a fling. The transcript records
wheel event timestamps before the jump so it can tell whether a stream was
active at the press. A wheel queued during the stream can still continue it
if the browser delivers the event after the timer that releases the landing
position.

| Event order | What the window does |
| --- | --- |
| Wheel stream is active when the reader jumps | A wheel within 250 ms of the previous wheel continues the stream. Until it goes quiet, the jump cancels those events where possible and restores the landing position if a non-cancelable event moves it. |
| Reader jumps after a pause, then wheels | The first wheel is the reader's and ends a move still under way. |
| Reader wheels after the pre-jump stream has gone quiet for 250 ms | The next wheel is the reader's and ends a move still under way. |

```mermaid
stateDiagram-v2
 [*] --> Shown
 Shown --> Asking: The reader is within a screen of the first turn shown, and an older place is unread / ask for the newest unread places
 Asking --> Shown: Page lands for the history held / its turns join above, the place is held
 Asking --> Shown: Page or refusal arrives for a history let go / dropped
 Asking --> Omitted: Gateway refuses the read for the current history / omit unread turns
 Omitted --> Shown: A replacement history arrives / show its newest turns
 Omitted --> Shown: The view lists every turn / show the complete view
 Shown --> Shown: History let go / only the view's turns are shown, the place is taken anew
```

## Bounded rule model

Three turns, oldest first, on a screen one unit tall. Turn 3 is the view's
turn and starts partway: its head is a place to read, one unit tall once read.
Turn 2 is not read; turn 1 is read or not, so a turn held from before a gap is
covered. Events are the reader scrolling anywhere (a jump to the end is a
scroll), asking for the newest unread places without a gap when the reader is
within a screen of the first turn shown, the page landing with all or only the
newest of the places asked, the history being let go once, and the layout pass.
A ghost records the point of content the reader had at the top of the screen
when they scrolled, counted from where that turn's own text starts. A reply
growing, measuring and drawing are left to `desktop-transcript-scroll`, which
models them.

- `NoGapShown`: no turn older than a place not read yet is shown.
- `PlaceHeld`: settled and away from the end, that point is still at the top
  of the screen, through turns joining above it, several in one page, and
  the head joining the partial turn.
- `EndFollowed`: settled and following the end, the end is shown.
- `StaleDropped`: every turn read belongs to the history held now.
- `TopAsks`: a settled reader at the top of what is shown, with an older
  place unread and no read under way, is one the next read is asked for, also
  when the whole chat shown fits on the screen.

The partial turn is held by its bottom only while its head is being read, so
a reply streaming into that same turn during that read moves the reader by
what it adds. Its head is read only when the reader is near its top, far from
where it streams; this is a known limit, not modeled.

## Model coverage

Disposition: direct model. It covers the shown stretch, the anchor through
turns joining above, the partial turn's bottom edge, the follow rule, the
trigger and the history tag on reads. Drawing, measuring and focus are covered
by `desktop-transcript-scroll`. The gateway adapter tests cover refusal
ordering, and the transcript and long-chat checks cover wheel ordering.
