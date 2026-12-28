---- MODULE SharedDocKeys ----
\* Who has a private document's key. The page's people list in Nessa Cloud says
\* who may come in. The key's own list says who can unlock. The gateway makes
\* the second follow the first, one step at a time for each page. Another of
\* the owner's devices may do the same at any moment.
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS People, MaxNews, MaxLost

Nothing == [op |-> "none", who |-> "none"]

VARIABLES may, has, step, other, asked, news, lost, late
vars == <<may, has, step, other, asked, news, lost, late>>

\* may: joined people on the page's list. has: people the key is locked for.
\* step: what this gateway is doing. other: the same for another device.
\* asked: people whose removal was answered here and who have not come back.
\* news: how often the list changed. late: this gateway gave the key to
\*   somebody whose removal it had answered.

Init ==
  /\ may = {} /\ has = {} /\ step = Nothing /\ other = Nothing /\ asked = {}
  /\ news = 0 /\ lost = 0 /\ late = FALSE

Joins(p) ==
  /\ p \notin may /\ news < MaxNews /\ news' = news + 1
  /\ may' = may \cup {p} /\ asked' = asked \ {p}
  /\ UNCHANGED <<has, step, other, lost, late>>

\* A removal here takes its turn with the key steps, so none that was decided
\* before it is still out.
RemoveHere(p) ==
  /\ p \in may /\ news < MaxNews /\ news' = news + 1 /\ step = Nothing
  /\ may' = may \ {p} /\ asked' = asked \cup {p}
  /\ step' = [op |-> "take", who |-> p]
  /\ UNCHANGED <<has, other, lost, late>>

RemoveElsewhere(p) ==
  /\ p \in may /\ news < MaxNews /\ news' = news + 1
  /\ may' = may \ {p}
  /\ UNCHANGED <<has, step, other, asked, lost, late>>

\* The gateway compares both lists as they are and picks one difference.
Wanted(p) ==
  IF p \in may \ has THEN [op |-> "give", who |-> p]
  ELSE IF p \in has \ may THEN [op |-> "take", who |-> p] ELSE Nothing

Compare(p) ==
  /\ step = Nothing /\ Wanted(p) # Nothing /\ step' = Wanted(p)
  /\ UNCHANGED <<may, has, other, asked, news, lost, late>>

CompareElsewhere(p) ==
  /\ other = Nothing /\ lost < MaxLost /\ Wanted(p) # Nothing /\ other' = Wanted(p)
  /\ lost' = lost + 1
  /\ UNCHANGED <<may, has, step, asked, news, late>>

Done(s) == IF s.op = "give" THEN has \cup {s.who} ELSE has \ {s.who}

Land ==
  /\ step # Nothing /\ has' = Done(step) /\ step' = Nothing
  /\ late' = (late \/ (step.op = "give" /\ step.who \in asked))
  /\ UNCHANGED <<may, other, asked, news, lost>>

LandElsewhere ==
  /\ other # Nothing /\ has' = Done(other) /\ other' = Nothing
  /\ UNCHANGED <<may, step, asked, news, lost, late>>

\* A step fails, or its answer is lost after it was done.
Lose ==
  /\ step # Nothing /\ lost < MaxLost /\ lost' = lost + 1 /\ step' = Nothing
  /\ \/ UNCHANGED has
     \/ has' = Done(step)
  /\ UNCHANGED <<may, other, asked, news, late>>

Gateway == Land \/ \E p \in People : Compare(p)

Next ==
  \/ Gateway \/ LandElsewhere \/ Lose
  \/ \E p \in People :
       Joins(p) \/ RemoveHere(p) \/ RemoveElsewhere(p) \/ CompareElsewhere(p)

Spec == Init /\ [][Next]_vars /\ WF_vars(Gateway) /\ WF_vars(LandElsewhere)

\* ---- Rules ----

\* After a removal is answered here, no earlier decision here gives the key back.
NeverGivenBack == ~late

\* While the two lists differ there is a step to take.
NeverStuck == has # may => step # Nothing \/ \E p \in People : ENABLED Compare(p)

\* When nobody comes or goes, the key's list becomes the people's list.
KeysFollowPeople == <>[](has = may)
====
