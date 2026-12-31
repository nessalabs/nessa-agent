-------------------------- MODULE ChatWorkCombine --------------------------
EXTENDS Naturals

MostPresses == 3

VARIABLES clash, moved, taken, marks, bare, ask, later, presses, asks, landed, how
vars == <<clash, moved, taken, marks, bare, ask, later, presses, asks, landed, how>>

project == <<clash, moved>>
copy == <<taken, marks, bare>>
Clashes == {"none", "marked", "bare", "both"}

Init ==
  /\ clash \in Clashes /\ moved = FALSE
  /\ taken = FALSE /\ marks = FALSE /\ bare = FALSE
  /\ ask = "none" /\ later = FALSE
  /\ presses = 0 /\ asks = 0
  /\ landed = FALSE /\ how = "not"

IsOpen == marks \/ ask # "well"
AtRest == ask \notin {"sending", "runs"}

Lands(by) ==
  /\ landed' = TRUE /\ how' = by
  /\ UNCHANGED <<project, copy, ask, later, asks>>
AsksAgain ==
  /\ ask' = "sending" /\ later' = FALSE
  /\ UNCHANGED <<project, copy, asks, landed, how>>
TakesIn ==
  /\ taken' = TRUE /\ clash' = "none"
  /\ marks' = (clash \in {"marked", "both"}) /\ bare' = (clash \in {"bare", "both"})
  /\ ask' = "sending" /\ later' = FALSE
  /\ UNCHANGED <<moved, asks, landed, how>>

Press ==
  /\ ~landed /\ AtRest /\ presses < MostPresses
  /\ presses' = presses + 1
  /\ IF taken /\ IsOpen THEN AsksAgain
     ELSE IF clash # "none" THEN TakesIn
     ELSE Lands("press")

IsAsked ==
  /\ ask = "sending" /\ ask' = "runs" /\ asks' = asks + 1
  /\ UNCHANGED <<project, copy, later, presses, landed, how>>
IsNotAsked ==
  /\ ask = "sending" /\ ask' = "lost"
  /\ UNCHANGED <<project, copy, later, presses, asks, landed, how>>
AgentCombines ==
  /\ ask = "runs" /\ marks /\ marks' = FALSE
  /\ UNCHANGED <<project, taken, bare, ask, later, presses, asks, landed, how>>
TurnEnds ==
  /\ ask = "runs" /\ ask' \in {"well", "badly"}
  /\ UNCHANGED <<project, copy, later, presses, asks, landed, how>>
Rewrites == ask = "runs" /\ taken /\ UNCHANGED vars
ThrowsAway ==
  /\ ask = "runs" /\ taken /\ taken' = FALSE
  /\ marks' = FALSE /\ bare' = FALSE /\ clash' \in Clashes \ {"none"}
  /\ UNCHANGED <<moved, ask, later, presses, asks, landed, how>>
PersonGoesOn ==
  /\ ~landed /\ ask # "none" /\ ~later
  /\ later' = TRUE /\ marks' \in {marks, FALSE}
  /\ UNCHANGED <<project, taken, bare, ask, presses, asks, landed, how>>
ProjectMoves ==
  /\ ~landed /\ taken /\ ~moved
  /\ moved' = TRUE /\ clash' \in Clashes
  /\ UNCHANGED <<copy, ask, later, presses, asks, landed, how>>

PersonEdits ==
  /\ ~landed /\ ask \in {"well", "badly", "lost"} /\ marks /\ marks' = FALSE
  /\ UNCHANGED <<project, taken, bare, ask, later, presses, asks, landed, how>>

IsTried ==
  /\ ~landed /\ taken /\ ask = "well" /\ ~later
  /\ ~bare /\ (marks \/ clash # "none")
  /\ later' = TRUE
  /\ UNCHANGED <<project, copy, ask, presses, asks, landed, how>>
AddsByItself ==
  /\ ~landed /\ taken /\ ask = "well" /\ ~later /\ ~marks /\ ~bare
  /\ clash = "none"
  /\ Lands("itself")
  /\ UNCHANGED presses

Next ==
  \/ Press \/ IsAsked \/ IsNotAsked \/ AgentCombines \/ TurnEnds
  \/ Rewrites \/ ThrowsAway \/ PersonGoesOn \/ PersonEdits \/ ProjectMoves
  \/ IsTried \/ AddsByItself
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ clash \in Clashes /\ moved \in BOOLEAN
  /\ taken \in BOOLEAN /\ marks \in BOOLEAN /\ bare \in BOOLEAN
  /\ ask \in {"none", "sending", "runs", "well", "badly", "lost"} /\ later \in BOOLEAN
  /\ presses \in 0..MostPresses /\ asks \in 0..MostPresses
  /\ landed \in BOOLEAN /\ how \in {"not", "press", "itself"}
MarksStayOut == landed => ~marks
OpenFilesAreRead == landed /\ bare => ask = "well" /\ how = "press"
OnlyTheAskedTurnAdds == how = "itself" => ask = "well" /\ ~later
OneAskForAPress == asks <= presses
NothingIsLeftOut == landed => clash = "none"
NoWaitForNothing ==
  ~landed /\ taken /\ ask = "well" /\ ~later /\ ~bare => ENABLED IsTried \/ ENABLED AddsByItself
AlwaysAWayOn == ~landed /\ presses < MostPresses => ENABLED Press \/ ~AtRest
=============================================================================
