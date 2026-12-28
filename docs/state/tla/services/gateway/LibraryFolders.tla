---- MODULE LibraryFolders ----
\* Two windows of one person move one artifact and two folders, and delete
\* folders. A window asks for what it saw to be possible. The store decides again
\* on what is there, in the transaction that carries the request out.
EXTENDS TLC

Folders == {"a", "b"}
Windows == {1, 2}

VARIABLES up, place, ask
vars == <<up, place, ask>>

\* up[f]: what folder f is in: top, another folder, or gone. place: what the
\* artifact is in. ask[w]: what window w asked for, or none.

None == <<"none", "none">>

Init ==
  /\ up = [f \in Folders |-> "top"] /\ place = "top"
  /\ ask = [w \in Windows |-> None]

There(to) == IF to = "top" THEN TRUE ELSE up[to] # "gone"

\* With two folders, a folder holds another one only directly.
Holds(f, to) == IF to = "top" THEN FALSE ELSE to = f \/ up[to] = f

Fits(what, to) ==
  /\ There(to)
  /\ IF what \in Folders THEN up[what] # "gone" /\ ~Holds(what, to) ELSE TRUE

\* Controls replace these.
FitsNow(what, to) == Fits(what, to)
Emptied(f, inside) == IF inside = f THEN up[f] ELSE inside

Ask(w, what, to) ==
  /\ ask[w] = None /\ Fits(what, to)
  /\ ask' = [ask EXCEPT ![w] = <<what, to>>]
  /\ UNCHANGED <<up, place>>

Take(w) ==
  LET what == ask[w][1]  to == ask[w][2]
  IN /\ ask[w] # None
     /\ ask' = [ask EXCEPT ![w] = None]
     /\ IF ~FitsNow(what, to) THEN UNCHANGED <<up, place>>
        ELSE IF what \in Folders THEN up' = [up EXCEPT ![what] = to] /\ UNCHANGED place
        ELSE place' = to /\ UNCHANGED up

\* What the folder held goes to where the folder was.
Delete(f) ==
  /\ up[f] # "gone"
  /\ up' = [g \in Folders |-> IF g = f THEN "gone" ELSE Emptied(f, up[g])]
  /\ place' = Emptied(f, place)
  /\ UNCHANGED ask

Next ==
  \/ \E w \in Windows :
       \/ Take(w)
       \/ \E what \in Folders \cup {"artifact"}, to \in Folders \cup {"top"} : Ask(w, what, to)
  \/ \E f \in Folders : Delete(f)

Spec == Init /\ [][Next]_vars

\* No folder is inside itself, directly or through the other one.
NoLoop == \A f, g \in Folders : ~(up[f] = g /\ up[g] = f)

\* Everything is in a place that is there.
NothingLost == There(place) /\ \A f \in Folders : IF up[f] = "gone" THEN TRUE ELSE There(up[f])
====
