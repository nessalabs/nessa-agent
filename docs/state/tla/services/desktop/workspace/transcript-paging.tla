---- MODULE TranscriptPaging ----
EXTENDS Integers, FiniteSets

\* Turns of one chat, oldest first. Turn 3 is the newest, the one the view
\* lists; it starts partway, so its head (one unit) is read like a turn.
Ks == 1..3
V == 1
Est == 1
None == [turns |-> {}, head |-> FALSE, gen |-> 0, on |-> FALSE]

VARIABLES read, size, head, top, pinned, anchor, seen, dirty, flight, gen, readGen, retake
vars == <<read, size, head, top, pinned, anchor, seen, dirty, flight, gen, readGen, retake>>

\* Each turn is a group of two rows: its stand-in while unread (or its unread
\* head), then its body once read. A row exists while its height is above 0.
Slots == {"wait", "body"}
Ink(k) == IF k = 3 /\ head = 0 THEN 1 ELSE 0
Hgt(k, s) == IF s = "wait"
               THEN IF ~read[k] \/ (k = 3 /\ head = 1) THEN Est ELSE 0
               ELSE IF read[k] THEN size[k] + Ink(k) ELSE 0
TurnH(k) == Hgt(k, "wait") + Hgt(k, "body")
RECURSIVE Sum(_, _)
Sum(a, b) == IF a > b THEN 0 ELSE TurnH(a) + Sum(a + 1, b)
Start(k) == Sum(1, k - 1)
Pos(k, s) == Start(k) + IF s = "body" THEN Hgt(k, "wait") ELSE 0
Total == Sum(1, 3)
Max == IF Total > V THEN Total - V ELSE 0
Rows == {<<k, s>> \in Ks \X Slots : Hgt(k, s) > 0}
Before(a, b) == a[1] < b[1] \/ (a[1] = b[1] /\ a[2] = "wait" /\ b[2] = "body")
Shows(r, t) == Pos(r[1], r[2]) < t + V /\ Pos(r[1], r[2]) + Hgt(r[1], r[2]) > t
TopRow(t) == CHOOSE r \in Rows : Pos(r[1], r[2]) + Hgt(r[1], r[2]) > t /\
               \A q \in Rows : Before(q, r) => Pos(q[1], q[2]) + Hgt(q[1], q[2]) <= t
\* The partial turn's body grows at its top when its head joins it, so it is
\* held by its bottom while that read is under way.
GrowsUp(r) == r = <<3, "body">> /\ head = 1 /\ flight.on /\ flight.head
Capture(t) == LET r == TopRow(t) IN
  [row |-> r, edge |-> IF GrowsUp(r) THEN "bottom" ELSE "top",
   off |-> IF GrowsUp(r) THEN Pos(r[1], r[2]) + Hgt(r[1], r[2]) - t ELSE Pos(r[1], r[2]) - t]
\* Where the content the reader has at the top sits: a point in a turn's
\* body counts from where its own text starts; a point in a stand-in counts
\* from where the turn starts, since what replaces it starts there.
Origin(p) == IF p.slot = "body" THEN Pos(p.turn, "body") + Ink(p.turn) ELSE Start(p.turn)
SeenAt(t) == LET r == TopRow(t) IN
  [turn |-> r[1], slot |-> r[2],
   at |-> t - (IF r[2] = "body" THEN Pos(r[1], "body") + Ink(r[1]) ELSE Start(r[1]))]
\* The anchor's row put back where it was; a row gone hands its place to the
\* first row of its group, which starts where it started.
Resolve(a) ==
  IF a.row \in Rows
    THEN (IF a.edge = "bottom" THEN Pos(a.row[1], a.row[2]) + Hgt(a.row[1], a.row[2])
          ELSE Pos(a.row[1], a.row[2])) - a.off
    ELSE LET g == IF Hgt(a.row[1], "wait") > 0 THEN <<a.row[1], "wait">> ELSE <<a.row[1], "body">>
         IN (IF a.edge = "bottom" THEN Pos(g[1], g[2]) + Hgt(g[1], g[2]) ELSE Pos(g[1], g[2])) - a.off
Clamp(x) == IF x < 0 THEN 0 ELSE IF x > Max THEN Max ELSE x
\* Stand-ins drawn: on screen or within one screen of it, as the stack draws.
Near(r, t) == Pos(r[1], r[2]) < t + 2 * V /\ Pos(r[1], r[2]) + Hgt(r[1], r[2]) > t - V
Waiting(t) == {k \in Ks : (<<k, "wait">> \in Rows) /\ Near(<<k, "wait">>, t)}

Init ==
  /\ flight = None /\ gen = 0 /\ readGen = [k \in Ks |-> 0] /\ retake = FALSE
  /\ read = [k \in Ks |-> k = 3] /\ head = 1
  /\ size = <<2, 1, 1>>
  /\ top = Max /\ pinned = TRUE /\ dirty = FALSE
  /\ anchor = Capture(Max) /\ seen = SeenAt(Max)

\* The reader scrolls, or a jump to the start or the latest lands: where they
\* stop decides whether they follow the end, and what they see is held.
Scroll ==
  /\ ~dirty
  /\ \E t \in 0..Max :
       top' = t /\ pinned' = (t = Max) /\ anchor' = Capture(t) /\ seen' = SeenAt(t)
  /\ dirty' = TRUE
  /\ UNCHANGED <<read, size, head, flight, gen, readGen, retake>>

\* Stand-ins drawn are asked for, one read at a time, tagged with the
\* history they were asked of.
Ask ==
  /\ ~dirty /\ ~flight.on /\ Waiting(top) # {}
  /\ \E s \in SUBSET Waiting(top) \ {{}} :
       /\ flight' = [turns |-> s \ {3}, head |-> 3 \in s, gen |-> gen, on |-> TRUE]
       \* Taken again as the read starts, so the partial turn is held by its
       \* bottom before its head can land.
       /\ anchor' = LET r == TopRow(top) IN
            IF 3 \in s /\ r = <<3, "body">>
              THEN [row |-> r, edge |-> "bottom", off |-> Pos(3, "body") + Hgt(3, "body") - top]
              ELSE anchor
  /\ UNCHANGED <<read, size, head, top, pinned, seen, dirty, gen, readGen, retake>>

\* The page comes back. Only a page of the history held now is joined in.
Land ==
  /\ ~dirty /\ flight.on
  /\ IF flight.gen = gen
       THEN /\ read' = [k \in Ks |-> read[k] \/ k \in flight.turns]
            /\ head' = IF flight.head THEN 0 ELSE head
            /\ readGen' = [k \in Ks |-> IF k \in flight.turns THEN flight.gen ELSE readGen[k]]
       ELSE UNCHANGED <<read, head, readGen>>
  /\ flight' = None /\ dirty' = TRUE
  /\ UNCHANGED <<size, top, pinned, anchor, seen, gen, retake>>

\* The history held is let go (the gateway refused a read of it): the turns
\* before the view are stand-ins again, and the reader's place is taken anew.
Reset ==
  /\ ~dirty /\ gen = 0
  /\ gen' = 1 /\ read' = [k \in Ks |-> k = 3] /\ head' = 1
  /\ dirty' = TRUE /\ retake' = TRUE
  /\ UNCHANGED <<size, top, pinned, flight, readGen, anchor, seen>>

\* One layout pass: the end for a reader following it, else the anchor put
\* back. Settled, what is on screen is taken as the place to hold next. A
\* reset is the one change the place is not held through: it is taken anew.
Layout ==
  /\ dirty
  /\ LET t2 == IF pinned \/ retake THEN (IF pinned THEN Max ELSE Clamp(top)) ELSE Clamp(Resolve(anchor))
     IN /\ top' = t2
        /\ dirty' = (t2 # top)
        /\ anchor' = IF t2 # top THEN anchor ELSE Capture(t2)
        /\ seen' = IF retake /\ t2 = top THEN SeenAt(t2) ELSE seen
        /\ retake' = (retake /\ t2 # top)
  /\ UNCHANGED <<read, size, head, pinned, flight, gen, readGen>>

Next == Scroll \/ Ask \/ Land \/ Reset \/ Layout
Spec == Init /\ [][Next]_vars

TypeOK == top \in 0..12 /\ gen \in 0..1 /\ head \in 0..1

\* Settled away from the end: the content the reader had at the top of the
\* screen is still there, through stand-ins replaced by turns of any height,
\* several in one page, and the newest turn's head joining its body. A reset
\* lets the history go: the place is taken anew where the screen is.
PlaceHeld == (~dirty /\ ~pinned) => Origin(seen) + seen.at = top
\* Settled and following the end: the end is shown.
EndFollowed == (~dirty /\ pinned) => top = Max
\* A turn read belongs to the history held now: a page asked of a history let
\* go is never joined in.
StaleDropped == \A k \in Ks \ {3} : read[k] => readGen[k] = gen
====
