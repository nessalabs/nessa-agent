---- MODULE TranscriptFollow ----
EXTENDS Integers

Ends == 0..4

VARIABLES top, end, floor, settled, pinned, left, place, dirty
vars == <<top, end, floor, settled, pinned, left, place, dirty>>

Min(a, b) == IF a < b THEN a ELSE b
\* How far the scroller reaches when its content ends at e: the floor keeps the reach it had at the last pass.
Hold(e) == IF e > floor THEN e ELSE floor
\* A position this close to an end follows it.
Near(t, e) == e - t < 2

Init ==
  /\ end = 2 /\ floor = 2 /\ top = 2 /\ settled = 2 /\ pinned = TRUE
  /\ left = FALSE /\ place = 2 /\ dirty = FALSE

\* The reader, or the host for them, moves the screen.
Scroll ==
  /\ ~dirty
  /\ \E t \in 0..Hold(end) : t # top /\ top' = t /\ place' = t /\ left' = ~Near(t, end)
  /\ dirty' = TRUE
  /\ UNCHANGED <<end, floor, settled, pinned>>

\* Content grows: a reply streams, a turn arrives.
Grow ==
  /\ ~dirty /\ end < 4 /\ end' = end + 1 /\ dirty' = TRUE
  /\ UNCHANGED <<top, floor, settled, pinned, left, place>>

\* Content is shorter, for a moment or for good, before any pass runs. The
\* browser lowers the position to what the scroller still reaches.
Shorten ==
  /\ ~dirty
  /\ \E less \in 1..2 :
       /\ end >= less
       /\ top' = Min(top, Hold(end - less))
       /\ \E back \in BOOLEAN : end' = IF back THEN end ELSE end - less
  /\ dirty' = TRUE
  /\ UNCHANGED <<floor, settled, pinned, left, place>>

\* The screen gets a little taller, for a moment or for good, so the browser
\* lowers a position at the end to fit. A screen that stays taller lowers
\* every position the scroller reaches, the floor's with it. Content may grow
\* in the same frame, before any pass runs. Only a position at the end of the
\* scroller's reach is lowered, and a reader there has not left the end.
Taller ==
  /\ ~dirty /\ end > 0 /\ floor > 0
  /\ top' = Min(top, floor - 1)
  /\ \E stays \in BOOLEAN, grown \in BOOLEAN :
       /\ floor' = IF stays THEN floor - 1 ELSE floor
       /\ end' = (IF stays THEN end - 1 ELSE end) + (IF grown THEN 1 ELSE 0)
       /\ end' \in Ends
  /\ left' = IF top = floor THEN FALSE ELSE left
  /\ place' = IF top = floor THEN floor - 1 ELSE place
  /\ dirty' = TRUE
  /\ UNCHANGED <<settled, pinned>>

\* Return to latest, or the person sends a message.
Follow ==
  /\ ~dirty /\ pinned' = TRUE /\ left' = FALSE /\ dirty' = TRUE
  /\ UNCHANGED <<top, end, floor, settled, place>>

\* One layout pass: it reads the position, lets the floor go, decides, and
\* sets the floor at the content's end. A position that changed is measured
\* from the end the reader saw: the one the last pass left, or a nearer one.
\* A reader that close to it is shown an end that grew since.
Pass ==
  /\ dirty
  /\ LET moved == top # settled
         seen == Min(end, floor)
         p2 == IF moved THEN Near(top, seen) ELSE pinned
         shown == p2 /\ (~moved \/ end > floor)
         t2 == IF shown THEN end ELSE Min(top, end)
     IN pinned' = p2 /\ top' = t2 /\ settled' = t2
  /\ floor' = end /\ place' = Min(place, end) /\ dirty' = FALSE
  /\ UNCHANGED <<end, left>>

Next == Scroll \/ Grow \/ Shorten \/ Taller \/ Follow \/ Pass
Spec == Init /\ [][Next]_vars

TypeOK == top \in Ends /\ end \in Ends /\ floor \in Ends /\ settled \in Ends /\ place \in Ends

\* Settled and following: the position is the end or just short of it.
EndFollowed == (~dirty /\ pinned) => Near(top, end)
\* Settled: the end stops being followed only where the reader left it.
FollowUntilReader == (~dirty /\ ~pinned) => left
\* Settled: a reader who left the end is where they stopped.
ReaderStays == (~dirty /\ left /\ ~Near(place, end)) => (~pinned /\ top = place)
\* Settled: the scroller reaches the content's end and no further.
FloorAtEnd == ~dirty => floor = end
====
