---- MODULE TranscriptFollow ----
EXTENDS Integers

Ends == 0..3

VARIABLES top, end, floor, settled, pinned, left, place, dirty
vars == <<top, end, floor, settled, pinned, left, place, dirty>>

Min(a, b) == IF a < b THEN a ELSE b
\* How far the scroller reaches when its content ends at e: the floor keeps the reach it had at the last pass.
Hold(e) == IF e > floor THEN e ELSE floor

Init ==
  /\ end = 1 /\ floor = 1 /\ top = 1 /\ settled = 1 /\ pinned = TRUE
  /\ left = FALSE /\ place = 1 /\ dirty = FALSE

\* The reader, or the host for them, moves the screen.
Scroll ==
  /\ ~dirty
  /\ \E t \in 0..Hold(end) : t # top /\ top' = t /\ place' = t /\ left' = (t < end)
  /\ dirty' = TRUE
  /\ UNCHANGED <<end, floor, settled, pinned>>

\* Content grows: a reply streams, a turn arrives.
Grow ==
  /\ ~dirty /\ end < 3 /\ end' = end + 1 /\ dirty' = TRUE
  /\ UNCHANGED <<top, floor, settled, pinned, left, place>>

\* Content is shorter, for a moment or for good, before any pass runs. The
\* browser lowers the position to what the scroller still reaches.
Shorten ==
  /\ ~dirty /\ end > 0
  /\ top' = Min(top, Hold(end - 1))
  /\ \E back \in BOOLEAN : end' = IF back THEN end ELSE end - 1
  /\ dirty' = TRUE
  /\ UNCHANGED <<floor, settled, pinned, left, place>>

\* The screen gets taller, so every position the scroller reaches is one
\* lower, the floor's with it, and the browser lowers the position to fit.
\* Content may grow in the same frame, before any pass runs.
Taller ==
  /\ ~dirty /\ end > 0 /\ floor > 0
  /\ top' = Min(top, floor - 1)
  /\ floor' = floor - 1
  /\ \E grown \in BOOLEAN : end' = IF grown THEN end ELSE end - 1
  /\ place' = Min(place, floor - 1)
  /\ dirty' = TRUE
  /\ UNCHANGED <<settled, pinned, left>>

\* Return to latest, or the person sends a message.
Follow ==
  /\ ~dirty /\ pinned' = TRUE /\ left' = FALSE /\ dirty' = TRUE
  /\ UNCHANGED <<top, end, floor, settled, place>>

\* One layout pass: it reads the position, lets the floor go, decides, and
\* sets the floor at the content's end.
Pass ==
  /\ dirty
  /\ LET clamped == top < settled /\ top = floor
         moved == top # settled /\ ~clamped
         p2 == IF moved THEN top >= end ELSE pinned
         t2 == IF p2 THEN end ELSE Min(top, end)
     IN pinned' = p2 /\ top' = t2 /\ settled' = t2
  /\ floor' = end /\ place' = Min(place, end) /\ dirty' = FALSE
  /\ UNCHANGED <<end, left>>

Next == Scroll \/ Grow \/ Shorten \/ Taller \/ Follow \/ Pass
Spec == Init /\ [][Next]_vars

TypeOK == top \in Ends /\ end \in Ends /\ floor \in Ends /\ settled \in Ends /\ place \in Ends

\* Settled and following: the end is shown.
EndFollowed == (~dirty /\ pinned) => top = end
\* Settled: the end stops being followed only where the reader left it.
FollowUntilReader == (~dirty /\ ~pinned) => left
\* Settled: a reader who left the end is where they stopped.
ReaderStays == (~dirty /\ left /\ place # end) => (~pinned /\ top = place)
\* Settled: the scroller reaches the content's end and no further.
FloorAtEnd == ~dirty => floor = end
====
