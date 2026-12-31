--------------------------- MODULE PullChecksCard ---------------------------
EXTENDS Integers, FiniteSets

CONSTANTS Last, Done, MaxSignIns

VARIABLES truth, account, shown, shownOf, seen, due, reading, back

vars == <<truth, account, shown, shownOf, seen, due, reading, back>>

Nothing == -1
Refused == -2

NothingOutstanding(flights) == flights = {}

Init ==
  /\ truth = 0
  /\ account = 0
  /\ shown = Nothing
  /\ shownOf = 0
  /\ seen = FALSE
  /\ due = FALSE
  /\ reading = {}
  /\ back = FALSE

GithubMoves ==
  /\ truth < Last
  /\ truth' = truth + 1
  /\ UNCHANGED <<account, shown, shownOf, seen, due, reading, back>>

CardSeen ==
  /\ ~seen
  /\ seen' = TRUE
  /\ due' = NothingOutstanding(reading)
  /\ UNCHANGED <<truth, account, shown, shownOf, reading, back>>

CardLeaves ==
  /\ seen
  /\ seen' = FALSE
  /\ due' = FALSE
  /\ UNCHANGED <<truth, account, shown, shownOf, reading, back>>

SignInChanges ==
  /\ account < MaxSignIns
  /\ account' = account + 1
  /\ shown' = Nothing
  /\ shownOf' = account'
  /\ due' = (seen /\ NothingOutstanding(reading))
  /\ UNCHANGED <<truth, seen, reading, back>>

ReadStarts ==
  /\ due
  /\ due' = FALSE
  /\ reading' = reading \cup {[of |-> account, value |-> truth]}
  /\ UNCHANGED <<truth, account, shown, shownOf, seen, back>>

Taken(f) == f.of = account

Answered(f) ==
  /\ f \in reading
  /\ reading' = reading \ {f}
  /\ IF Taken(f)
       THEN /\ shown' = f.value
            /\ shownOf' = f.of
            /\ back' = (back \/ f.value < shown)
            /\ due' = (seen /\ f.value \notin Done)
       ELSE /\ UNCHANGED <<shown, shownOf, back>>
            /\ due' = seen
  /\ UNCHANGED <<truth, account, seen>>

CannotBeRead(f) ==
  /\ f \in reading
  /\ reading' = reading \ {f}
  /\ shown' = IF Taken(f) THEN Nothing ELSE shown
  /\ due' = seen
  /\ UNCHANGED <<truth, account, shownOf, seen, back>>

MayNotRead(f) ==
  /\ f \in reading
  /\ reading' = reading \ {f}
  /\ IF Taken(f)
       THEN /\ shown' = Refused
            /\ due' = FALSE
       ELSE /\ UNCHANGED shown
            /\ due' = seen
  /\ UNCHANGED <<truth, account, shownOf, seen, back>>

Lost(f) ==
  /\ f \in reading
  /\ reading' = reading \ {f}
  /\ due' = seen
  /\ UNCHANGED <<truth, account, shown, shownOf, seen, back>>

Next ==
  \/ GithubMoves
  \/ CardSeen
  \/ CardLeaves
  \/ SignInChanges
  \/ ReadStarts
  \/ \E f \in reading : 
       \/ Answered(f)
       \/ CannotBeRead(f)
       \/ MayNotRead(f)
       \/ Lost(f)

Spec == Init /\ [][Next]_vars

StartsOnlyWhileSeen == due => seen

OneReadAtATime == Cardinality(reading) + (IF due THEN 1 ELSE 0) <= 1

NeverGoesBack == ~back

ShownIsOfThisSignIn == shown # Nothing => shownOf = account

NeverLeftWaiting ==
  seen /\ ~due /\ reading = {} => shown \in Done \cup {Refused}
=============================================================================
