---- MODULE TranscriptPaging ----
EXTENDS Integers, FiniteSets

\* Turns of one chat, oldest first. Turn 3 is the newest, the one the view
\* lists; it starts partway, so its head (one unit) is a place to read like a
\* turn. Turn 1 may be known already (held from an earlier frame) while turn 2
\* is not: a gap between what is held and the view.
Ks == 1..3
V == 1
None == [places |-> {}, gen |-> 0, on |-> FALSE]

VARIABLES read, head, top, pinned, anchor, seen, dirty, flight, gen, readGen, retake
vars == <<read, head, top, pinned, anchor, seen, dirty, flight, gen, readGen, retake>>

Size == <<1, 1, 1>>
\* Places not read yet: older turns, and the newest turn's head (place 3).
Unread == {k \in 1..2 : ~read[k]} \cup (IF head = 1 THEN {3} ELSE {})
\* The newest place not read: nothing older than it is shown.
Edge == IF Unread = {} THEN 0 ELSE CHOOSE k \in Unread : \A j \in Unread : j <= k
Shown(k) == k = 3 \/ k > Edge
Rows == {k \in Ks : Shown(k)}
\* The newest turn's head, once read, joins its body at the top.
Ink(k) == IF k = 3 /\ head = 0 THEN 1 ELSE 0
Hgt(k) == IF Shown(k) THEN Size[k] + Ink(k) ELSE 0
RECURSIVE Sum(_, _)
Sum(a, b) == IF a > b THEN 0 ELSE Hgt(a) + Sum(a + 1, b)
Pos(k) == Sum(1, k - 1)
Total == Sum(1, 3)
Max == IF Total > V THEN Total - V ELSE 0
TopRow(t) == CHOOSE k \in Rows : Pos(k) + Hgt(k) > t /\
               \A j \in Rows : j < k => Pos(j) + Hgt(j) <= t
\* The partial turn grows at its top when its head joins it, so it is held by
\* its bottom while that read is under way.
GrowsUp(k) == k = 3 /\ flight.on /\ 3 \in flight.places
Capture(t) == LET k == TopRow(t) IN
  [row |-> k, edge |-> IF GrowsUp(k) THEN "bottom" ELSE "top",
   off |-> IF GrowsUp(k) THEN Pos(k) + Hgt(k) - t ELSE Pos(k) - t]
\* Where the content the reader has at the top sits, counted from where the
\* turn's own text starts.
Origin(p) == Pos(p.turn) + Ink(p.turn)
SeenAt(t) == LET k == TopRow(t) IN [turn |-> k, at |-> t - (Pos(k) + Ink(k))]
Resolve(a) == (IF a.edge = "bottom" THEN Pos(a.row) + Hgt(a.row) ELSE Pos(a.row)) - a.off
Clamp(x) == IF x < 0 THEN 0 ELSE IF x > Max THEN Max ELSE x
\* The reader is within a screen of the first turn shown.
Wants(t) == t < V

Init ==
  /\ flight = None /\ gen = 0 /\ readGen = [k \in 1..2 |-> 0] /\ retake = FALSE
  /\ \E known \in BOOLEAN : read = [k \in 1..2 |-> k = 1 /\ known]
  /\ head = 1
  /\ top = Max /\ pinned = TRUE /\ dirty = FALSE
  /\ anchor = Capture(Max) /\ seen = SeenAt(Max)

\* The reader scrolls, or a jump to the latest lands: where they stop decides
\* whether they follow the end, and what they see is held.
Scroll ==
  /\ ~dirty
  /\ \E t \in 0..Max :
       top' = t /\ pinned' = (t = Max) /\ anchor' = Capture(t) /\ seen' = SeenAt(t)
  /\ dirty' = TRUE
  /\ UNCHANGED <<read, head, flight, gen, readGen, retake>>

\* Near the first turn shown, the newest unread places are asked for, one read
\* at a time, newest first and without a gap, tagged with the history held.
Ask ==
  /\ ~dirty /\ ~flight.on /\ Edge > 0 /\ Wants(top)
  /\ \E from \in 1..Edge :
       /\ \A k \in from..Edge : k \in Unread
       /\ flight' = [places |-> from..Edge, gen |-> gen, on |-> TRUE]
       \* Taken again as the read starts, so the partial turn is held by its
       \* bottom before its head can land.
       /\ anchor' = LET k == TopRow(top) IN
            IF Edge = 3 /\ k = 3
              THEN [row |-> 3, edge |-> "bottom", off |-> Pos(3) + Hgt(3) - top]
              ELSE anchor
  /\ UNCHANGED <<read, head, top, pinned, seen, dirty, gen, readGen, retake>>

\* The page comes back, with all or only the newest of the places asked. Only
\* a page of the history held now is joined in.
Land ==
  /\ ~dirty /\ flight.on
  /\ \E got \in SUBSET flight.places :
       /\ got # {}
       /\ \A k \in flight.places : k > (CHOOSE m \in got : \A j \in got : m <= j) => k \in got
       /\ IF flight.gen = gen
            THEN /\ read' = [k \in 1..2 |-> read[k] \/ k \in got]
                 /\ head' = IF 3 \in got THEN 0 ELSE head
                 /\ readGen' = [k \in 1..2 |-> IF k \in got THEN flight.gen ELSE readGen[k]]
            ELSE UNCHANGED <<read, head, readGen>>
  /\ flight' = None /\ dirty' = TRUE
  /\ UNCHANGED <<top, pinned, anchor, seen, gen, retake>>

\* The history held is let go (the gateway refused a read of it): what was
\* read before the view goes, and the reader's place is taken anew.
Reset ==
  /\ ~dirty /\ gen = 0
  /\ gen' = 1 /\ read' = [k \in 1..2 |-> FALSE] /\ head' = 1
  /\ dirty' = TRUE /\ retake' = TRUE
  /\ anchor' = [anchor EXCEPT !.row = 3]
  /\ UNCHANGED <<top, pinned, flight, readGen, seen>>

\* One layout pass: the end for a reader following it, else the anchor put
\* back. Settled, what is on screen is taken as the place to hold next.
Layout ==
  /\ dirty
  /\ LET t2 == IF pinned \/ retake THEN (IF pinned THEN Max ELSE Clamp(top)) ELSE Clamp(Resolve(anchor))
     IN /\ top' = t2
        /\ dirty' = (t2 # top)
        /\ anchor' = IF t2 # top THEN anchor ELSE Capture(t2)
        /\ seen' = IF retake /\ t2 = top THEN SeenAt(t2) ELSE seen
        /\ retake' = (retake /\ t2 # top)
  /\ UNCHANGED <<read, head, pinned, flight, gen, readGen>>

Next == Scroll \/ Ask \/ Land \/ Reset \/ Layout
Spec == Init /\ [][Next]_vars

TypeOK == top \in 0..6 /\ gen \in 0..1 /\ head \in 0..1 /\ Edge \in 0..3

\* What is shown runs from the newest turn back without a gap: no turn older
\* than a place not read yet is shown.
NoGapShown == \A k \in Rows \ {3} : \A u \in Unread : k > u
\* Settled away from the end: the content the reader had at the top of the
\* screen is still there, through turns of any height joining above it,
\* several in one page, and the newest turn's head joining its body.
PlaceHeld == (~dirty /\ ~pinned) => Origin(seen) + seen.at = top
\* Settled and following the end: the end is shown.
EndFollowed == (~dirty /\ pinned) => top = Max
\* A turn read belongs to the history held now.
StaleDropped == \A k \in 1..2 : read[k] => readGen[k] = gen
\* A settled reader at the top of what is shown, with something older not
\* read and no read under way, is a reader the next read is asked for.
TopAsks == (~dirty /\ ~flight.on /\ top = 0 /\ Edge > 0) => Wants(top)
====
