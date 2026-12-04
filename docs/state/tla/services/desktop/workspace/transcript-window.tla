---- MODULE TranscriptWindow ----
EXTENDS Integers, FiniteSets

Ks == 1..3
V == 1
Est == 1

VARIABLES first, size, ink, known, mounted, top, pinned, held, anchor, reading, focus, dirty, seen
vars == <<first, size, ink, known, mounted, top, pinned, held, anchor, reading, focus, dirty, seen>>

Loaded == first..3
H(k) == IF k \in mounted THEN size[k] ELSE IF known[k] = 0 THEN Est ELSE known[k]
RECURSIVE SumH(_, _)
SumH(a, b) == IF a > b THEN 0 ELSE H(a) + SumH(a + 1, b)
Pos(k) == SumH(first, k - 1)
Total == SumH(first, 3)
Max == IF Total > V THEN Total - V ELSE 0
Shows(k, t) == Pos(k) < t + V /\ Pos(k) + H(k) > t
Visible(t) == {k \in Loaded : Shows(k, t)}
Kept == IF focus \in Loaded THEN {focus} ELSE {}

TopItem(t) == CHOOSE k \in Loaded : Pos(k) + H(k) > t /\ \A j \in Loaded : j < k => Pos(j) + H(j) <= t
\* What the reader sees at the top edge, as a point inside its item's content.
Capture(t, r) == [key |-> TopItem(t),
               edge |-> IF TopItem(t) = first /\ r THEN "bottom" ELSE "top",
               off |-> IF TopItem(t) = first /\ r
                       THEN Pos(TopItem(t)) + H(TopItem(t)) - t
                       ELSE Pos(TopItem(t)) - t]
EdgePos(a) == IF a.edge = "bottom" THEN Pos(a.key) + H(a.key) ELSE Pos(a.key)
Clamp(x) == IF x < 0 THEN 0 ELSE IF x > Max THEN Max ELSE x

Init ==
  /\ first = 3 /\ size = [k \in Ks |-> IF k = 2 THEN 1 ELSE 2] /\ ink = [k \in Ks |-> 0]
  /\ known = [k \in Ks |-> IF k = 3 THEN 2 ELSE 0] /\ mounted = {3}
  /\ top = 1 /\ pinned = TRUE /\ held = FALSE /\ reading = FALSE /\ focus = 0 /\ dirty = FALSE
  /\ anchor = [key |-> 3, edge |-> "top", off |-> -1]
  /\ seen = [key |-> 3, at |-> 0]

\* The reader scrolls: the window decides pinned from the distance to the end,
\* and the window records what is at the top of the screen. A move decides
\* this the same way during a hold, so a hold is explored without one.
Scroll ==
  /\ ~dirty /\ ~held
  /\ \E t \in 0..Max :
       /\ top' = t /\ pinned' = (t = Max) /\ anchor' = Capture(t, reading)
       /\ seen' = [key |-> TopItem(t), at |-> t - Pos(TopItem(t)) - ink[TopItem(t)]]
  /\ dirty' = TRUE
  /\ UNCHANGED <<first, size, ink, known, mounted, held, reading, focus>>

\* Near the top with earlier turns to read: the read starts and the place is held.
StartRead ==
  /\ ~dirty /\ first > 1 /\ ~reading /\ Pos(TopItem(top)) = 0
  /\ reading' = TRUE /\ anchor' = Capture(top, TRUE)
  /\ UNCHANGED <<first, size, ink, known, mounted, top, pinned, held, focus, dirty, seen>>

\* The page lands: one older item above, and the first shown item's head grows at its top.
Prepend ==
  /\ ~dirty /\ reading /\ first > 1
  /\ first' = first - 1 /\ reading' = FALSE
  /\ \E g \in {1} : /\ size' = [size EXCEPT ![first] = @ + g] /\ ink' = [ink EXCEPT ![first] = @ + g]
  /\ dirty' = TRUE
  /\ UNCHANGED <<known, mounted, top, pinned, held, anchor, focus, seen>>

\* A drawn item grows at its bottom: a streaming reply or a tool opened downward.
Grow ==
  /\ ~dirty
  /\ \E k \in mounted \cap {3} : /\ size[k] < 4 /\ ~(k = first /\ reading) /\ size' = [size EXCEPT ![k] = @ + 1]
  /\ dirty' = TRUE
  /\ UNCHANGED <<first, ink, known, mounted, top, pinned, held, anchor, reading, focus, seen>>

\* The host holds the end still while a disclosure opens at it; the place the
\* reader has now is what is held until the hold ends. Focus is orthogonal to
\* the hold and stays as it is during one, which keeps the model in bounds.
Hold ==
  /\ ~dirty /\ pinned /\ ~held /\ ~reading /\ focus = 0 /\ held' = TRUE
  /\ seen' = [key |-> TopItem(top), at |-> top - Pos(TopItem(top)) - ink[TopItem(top)]]
  /\ UNCHANGED <<first, size, ink, known, mounted, top, pinned, anchor, reading, focus, dirty>>
\* The motion is over: where the reader is decides whether they follow the end.
Release ==
  /\ ~dirty /\ held /\ held' = FALSE /\ pinned' = (top = Max)
  /\ dirty' = TRUE
  /\ UNCHANGED <<first, size, ink, known, mounted, top, anchor, reading, focus, seen>>

Focus ==
  /\ ~dirty /\ ~held /\ focus = 0 /\ 3 \in mounted /\ focus' = 3
  /\ dirty' = TRUE
  /\ UNCHANGED <<first, size, ink, known, mounted, top, pinned, held, anchor, reading, seen>>
Blur ==
  /\ ~dirty /\ ~held /\ focus # 0 /\ focus' = 0 /\ dirty' = TRUE
  /\ UNCHANGED <<first, size, ink, known, mounted, top, pinned, held, anchor, reading, seen>>

\* One layout pass: measure what is drawn, put the reader back (end, or the held
\* place), then draw what that position shows. Repeats until nothing changes.
Layout ==
  /\ dirty
  /\ LET k2 == [k \in Ks |-> IF k \in mounted THEN size[k] ELSE known[k]]
         t2 == IF pinned /\ ~held THEN Max ELSE Clamp(EdgePos(anchor) - anchor.off)
     IN /\ known' = k2
        /\ top' = t2
        /\ mounted' = Visible(t2) \cup Kept
        /\ dirty' = (mounted' # mounted \/ t2 # top \/ k2 # known)
        \* Settled: nothing moved in this pass, so what is on screen now is
        \* what the next change must hold.
        /\ anchor' = IF dirty' THEN anchor ELSE Capture(top, reading)
  /\ UNCHANGED <<first, size, ink, pinned, held, reading, focus, seen>>

Next == Scroll \/ Hold \/ Release \/ StartRead \/ Prepend \/ Grow \/ Focus \/ Blur \/ Layout
Spec == Init /\ [][Next]_vars

TypeOK == first \in Ks /\ mounted \subseteq Loaded /\ top \in 0..12 /\ focus \in 0..3

\* Settled and not following the end, or holding it: the text the reader had at the top of
\* the screen is still at the top of the screen.
PlaceHeld == (~dirty /\ (~pinned \/ held)) => Pos(seen.key) + ink[seen.key] + seen.at = top
\* Settled and following an end nothing holds: the end is shown.
EndFollowed == (~dirty /\ pinned /\ ~held) => top = Max
\* Settled: everything on screen is drawn, and drawn at its measured size.
ScreenDrawn == ~dirty => Visible(top) \subseteq mounted
MeasuredDrawn == ~dirty => \A k \in mounted : known[k] = size[k]
\* The focused item stays drawn wherever the reader scrolls.
FocusDrawn == focus # 0 => focus \in mounted
\* Nothing but the screen and the focused item is drawn.
OnlyNeeded == ~dirty => mounted \subseteq Visible(top) \cup Kept
====
