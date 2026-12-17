---- MODULE BrowserPageCover ----
\* The native page is drawn above the window's HTML, so a card, menu or
\* dialog over it is hidden underneath. Before an overlay can be seen, the
\* page is swapped for a full-size picture of itself and only then hidden;
\* when the overlay goes, the page is shown first and the picture removed
\* after. `stepCover` (src/desktop/browser/page-cover.ts) owns the swap.
\*
\* The window asks for a picture (numbered `ask`, stamped with the page's
\* generation), draws it under the page, waits for it to paint, hides the
\* page, and lets the overlay be seen. Every native answer (snapshot reply,
\* place reply) arrives later and in order; the page can move to a new
\* document at any time; overlays come and go at any time. A picture taken
\* ahead (on hover) can serve the next overlay while it is fresh.
\*
\* c is the reducer's state. native is the real native view. snaps are
\* snapshot requests in flight, places the place requests in flight (FIFO).
\* painted: the picture in the slot has decoded and is on screen. mount
\* counts the pictures put in the slot; decodes are the decode reports in
\* flight, each for the mount it was started for and the request it names.
EXTENDS Naturals, Sequences

MaxAsk == 2
MaxGen == 1
MaxPlaces == 3
MaxMount == 2

VARIABLES c, gen, over, native, snaps, places, painted, issued, mount, decodes
vars == <<c, gen, over, native, snaps, places, painted, issued, mount, decodes>>

Kinds == {"live", "asking", "painting", "hiding", "covered", "bare", "revealing"}

Live(a, p, pg) == [k |-> "live", ask |-> a, g |-> 0, ahead |-> FALSE, pic |-> p, picGen |-> pg, hidden |-> FALSE, again |-> FALSE]
Asking(a, g, ah) == [k |-> "asking", ask |-> a, g |-> g, ahead |-> ah, pic |-> 0, picGen |-> 0, hidden |-> FALSE, again |-> FALSE]
With(k, x) == [x EXCEPT !.k = k]

TypeOK ==
  /\ c.k \in Kinds
  /\ c.ask \in 0..MaxAsk
  /\ gen \in 0..MaxGen
  /\ over \in BOOLEAN
  /\ native \in {"shown", "hidden"}
  /\ painted \in BOOLEAN

\* The picture drawn in the slot (its request number), or 0.
Slot(x) == IF x.k \in {"painting", "hiding", "covered", "revealing"} THEN x.pic ELSE 0

Holds(x) ==
  \/ x.k = "asking" /\ ~x.ahead
  \/ x.k \in {"painting", "hiding"}
  \/ x.k = "bare" /\ ~x.hidden
  \/ x.k = "revealing" /\ x.again

\* Issue the one request the new state needs, once per request number.
Work(x) ==
  CASE x.k = "asking" -> <<"snap", x.ask>>
    [] x.k = "hiding" -> <<"hide", x.ask>>
    [] x.k = "bare" /\ ~x.hidden -> <<"hide", x.ask>>
    [] x.k = "revealing" -> <<"show", x.ask>>
    [] OTHER -> <<"none", 0>>

\* A picture put in the slot is a new image: it starts decoding.
Mounted(x) ==
  IF x.k = "painting" /\ c.k # "painting"
    THEN /\ mount' = mount + 1
         /\ decodes' = decodes \cup {[ask |-> x.ask, m |-> mount + 1]}
    ELSE UNCHANGED <<mount, decodes>>

\* s: the snapshot requests in flight before this step's own request.
BecomeFrom(x, s) ==
  LET w == Work(x) IN
  /\ c' = x
  /\ Mounted(x)
  /\ painted' = (painted /\ Slot(x) = Slot(c) /\ ~(x.k = "painting" /\ c.k # "painting"))
  /\ IF w[1] = "none" \/ w \in issued
       THEN /\ snaps' = s /\ UNCHANGED <<issued, places>>
       ELSE /\ issued' = issued \cup {w}
            /\ IF w[1] = "snap"
                 THEN /\ snaps' = s \cup {[ask |-> w[2], g |-> gen]}
                      /\ UNCHANGED places
                 ELSE /\ places' = Append(places, [ask |-> w[2], to |-> IF w[1] = "hide" THEN "hidden" ELSE "shown"])
                      /\ snaps' = s

Become(x) == BecomeFrom(x, snaps)

Init ==
  /\ c = Live(0, 0, 0)
  /\ gen = 0 /\ over = FALSE /\ native = "shown"
  /\ snaps = {} /\ places = <<>> /\ painted = FALSE /\ issued = {}
  /\ mount = 0 /\ decodes = {}

\* An overlay comes over the page. A picture taken ahead serves it if it is
\* fresh (time is abstract: fresh is chosen) and of the same document.
\* Also the window's regular check finding the overlay still there.
OverlayCame(fresh) ==
  /\ c.ask < MaxAsk
  /\ mount < MaxMount
  /\ over' = TRUE
  /\ Become(
       CASE c.k = "live" /\ c.pic # 0 /\ c.picGen = gen /\ fresh ->
              [With("painting", c) EXCEPT !.ask = c.ask + 1, !.pic = c.ask + 1]
         [] c.k = "live" -> Asking(c.ask + 1, gen, FALSE)
         [] c.k = "asking" /\ c.ahead -> [c EXCEPT !.ahead = FALSE]
         [] c.k = "revealing" -> [c EXCEPT !.again = TRUE]
         [] OTHER -> c)
  /\ UNCHANGED <<gen, native>>

OverlayWent ==
  /\ over' = FALSE
  /\ Become(
       CASE c.k = "asking" -> [c EXCEPT !.ahead = TRUE]
         [] c.k = "painting" -> Live(c.ask, c.pic, c.picGen)
         [] c.k \in {"hiding", "covered"} -> [With("revealing", c) EXCEPT !.again = FALSE]
         [] c.k = "bare" -> [With("revealing", c) EXCEPT !.pic = 0, !.again = FALSE]
         [] c.k = "revealing" -> [c EXCEPT !.again = FALSE]
         [] OTHER -> c)
  /\ UNCHANGED <<gen, native>>

Prepare ==
  /\ c.k = "live" /\ c.ask < MaxAsk
  /\ Become(Asking(c.ask + 1, gen, TRUE))
  /\ UNCHANGED <<gen, over, native>>

\* The page moves to a new document by itself; the window reads it.
Move ==
  /\ gen < MaxGen
  /\ c.k \in {"asking", "painting"} => c.ask < MaxAsk
  /\ gen' = gen + 1
  /\ LET x == CASE c.k = "live" /\ c.pic # 0 /\ c.picGen # gen + 1 -> [c EXCEPT !.pic = 0]
                [] c.k \in {"asking", "painting"} ->
                     Asking(c.ask + 1, gen + 1, c.k = "asking" /\ c.ahead)
                [] OTHER -> c
     IN /\ c' = x
        /\ painted' = (painted /\ Slot(x) = Slot(c))
        /\ LET w == Work(x) IN
           IF w[1] = "none" \/ w \in issued
             THEN UNCHANGED <<issued, snaps, places>>
             ELSE /\ issued' = issued \cup {w}
                  /\ snaps' = snaps \cup {[ask |-> w[2], g |-> gen + 1]}
                  /\ UNCHANGED places
  /\ UNCHANGED <<over, native, mount, decodes>>

Pictured(f) ==
  /\ f \in snaps
  /\ mount < MaxMount
  /\ snaps' = snaps \ {f}
  /\ LET keep == c.k = "asking" /\ f.ask = c.ask /\ f.g = c.g IN
     LET x == IF ~keep THEN c
              ELSE IF c.ahead THEN Live(c.ask, f.ask, f.g)
              ELSE [k |-> "painting", ask |-> c.ask, g |-> 0, ahead |-> FALSE, pic |-> f.ask, picGen |-> f.g, hidden |-> FALSE, again |-> FALSE]
     IN /\ c' = x
        /\ Mounted(x)
        /\ painted' = (painted /\ Slot(x) = Slot(c))
  /\ UNCHANGED <<gen, over, native, places, issued>>

Failed(f) ==
  /\ f \in snaps
  /\ IF c.k = "asking" /\ f.ask = c.ask
       THEN BecomeFrom(IF c.ahead THEN Live(c.ask, 0, 0)
                       ELSE [k |-> "bare", ask |-> c.ask, g |-> 0, ahead |-> FALSE, pic |-> 0, picGen |-> 0, hidden |-> FALSE, again |-> FALSE],
                       snaps \ {f})
       ELSE /\ snaps' = snaps \ {f}
            /\ UNCHANGED <<c, painted, issued, places, mount, decodes>>
  /\ UNCHANGED <<gen, over, native>>

\* The window stops waiting for a picture (askMs) while the request is
\* still in flight: its reply may still arrive later.
TimedOut ==
  /\ c.k = "asking"
  /\ \E f \in snaps : f.ask = c.ask
  /\ Become(IF c.ahead THEN Live(c.ask, 0, 0)
             ELSE [k |-> "bare", ask |-> c.ask, g |-> 0, ahead |-> FALSE, pic |-> 0, picGen |-> 0, hidden |-> FALSE, again |-> FALSE])
  /\ UNCHANGED <<gen, over, native>>

\* The picture in the slot cannot be drawn (an image error, or it takes
\* longer than askMs): the page is hidden with nothing in its place.
DrawFailed ==
  /\ c.k = "painting"
  /\ Become([k |-> "bare", ask |-> c.ask, g |-> 0, ahead |-> FALSE, pic |-> 0, picGen |-> 0, hidden |-> FALSE, again |-> FALSE])
  /\ UNCHANGED <<gen, over, native>>

\* A decode report arrives, maybe from an image no longer in the slot. Only
\* the image in the slot being drawn makes it painted; the window acts on
\* the report when it names the request it is painting.
Decoded(d) ==
  /\ d \in decodes
  /\ decodes' = decodes \ {d}
  /\ LET drawn == painted \/ (d.m = mount /\ Slot(c) # 0) IN
     IF c.k = "painting" /\ d.ask = c.ask
       THEN /\ painted' = drawn
            /\ LET x == With("hiding", c) IN
               /\ c' = x
               /\ LET w == Work(x) IN
                  IF w \in issued THEN UNCHANGED <<issued, places>>
                  ELSE /\ issued' = issued \cup {w}
                       /\ places' = Append(places, [ask |-> w[2], to |-> "hidden"])
       ELSE /\ painted' = drawn
            /\ UNCHANGED <<c, issued, places>>
  /\ UNCHANGED <<gen, over, native, snaps, mount>>

Place ==
  /\ places # <<>>
  /\ (c.k = "revealing" /\ c.again) => c.ask < MaxAsk
  /\ LET p == Head(places) IN
     /\ native' = p.to
     /\ places' = Tail(places)
     /\ LET x == CASE p.to = "hidden" /\ p.ask = c.ask /\ c.k = "hiding" -> With("covered", c)
                   [] p.to = "hidden" /\ p.ask = c.ask /\ c.k = "bare" -> [c EXCEPT !.hidden = TRUE]
                   [] p.to = "shown" /\ p.ask = c.ask /\ c.k = "revealing" /\ c.again ->
                        Asking(c.ask + 1, gen, FALSE)
                   [] p.to = "shown" /\ p.ask = c.ask /\ c.k = "revealing" /\ ~c.again -> Live(c.ask, 0, 0)
                   [] OTHER -> c
        IN /\ c' = x
           /\ painted' = (painted /\ Slot(x) = Slot(c))
           /\ LET w == Work(x) IN
              IF w[1] = "snap" /\ w \notin issued
                THEN /\ issued' = issued \cup {w}
                     /\ snaps' = snaps \cup {[ask |-> w[2], g |-> gen]}
                ELSE UNCHANGED <<issued, snaps>>
  /\ UNCHANGED <<gen, over, mount, decodes>>

\* The native side refuses a place request (set_bounds or set_visible
\* fails): the view stays as it was. The window keeps its state, and asks
\* again after a short wait if the request is still the one its state
\* needs (in the code, under a new try number).
Refused ==
  /\ places # <<>>
  /\ LET p == Head(places) IN
     LET w == Work(c) IN
     IF p.ask = c.ask /\ w[1] = (IF p.to = "hidden" THEN "hide" ELSE "show")
       THEN /\ places' = Append(Tail(places), p)
            /\ c' = c \* refused: the state waits
       ELSE /\ places' = Tail(places)
            /\ c' = c
  /\ UNCHANGED <<gen, over, native, snaps, painted, issued, mount, decodes>>

Next ==
  \/ \E fresh \in BOOLEAN : OverlayCame(fresh)
  \/ OverlayWent
  \/ Prepare
  \/ Move
  \/ \E f \in snaps : Pictured(f) \/ Failed(f)
  \/ TimedOut
  \/ DrawFailed
  \/ \E d \in decodes : Decoded(d)
  \/ Place /\ Len(places) <= MaxPlaces
  \/ Refused

Spec == Init /\ [][Next]_vars

Bare == c.k = "bare" \/ (c.k = "revealing" /\ c.pic = 0)

\* The page is never hidden with nothing painted in its place, unless no
\* picture could be taken.
NeverBlank == native = "hidden" /\ ~Bare => painted

\* An overlay the window knows about is let through only once the page is
\* off screen. (live and a picture taken ahead are states the window has not
\* yet told an overlay about; its next check moves them.)
Told == ~(c.k = "live" \/ (c.k = "asking" /\ c.ahead))
OverlaySeenOverHiddenPage == over /\ Told /\ ~Holds(c) => native = "hidden"

\* A picture being painted is of the page's current document.
PaintingIsCurrent == c.k = "painting" => c.picGen = gen

\* A picture in the slot answers the latest request.
LatestPicture == c.k \in {"painting", "hiding", "covered"} => c.pic = c.ask
====
