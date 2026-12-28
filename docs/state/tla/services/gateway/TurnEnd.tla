------------------------------ MODULE TurnEnd ------------------------------
EXTENDS Naturals

CONSTANTS Turns, Crashes

WaitsForOwed == TRUE
AsksForContinuation == TRUE
PlansFirst == TRUE
WaitsWhileSent == TRUE
GoesOnWithIt == TRUE

VARIABLES
  allowed,   \* the person lets Nessa go on after a usage limit
  turn,      \* the message's turn, then each continuation of it
  row,       \* the continuation kept for a turn that hit the limit
  up,        \* the gateway runs
  crashes,
  at,        \* the turn the follow reads
  asks,      \* it saw the limit and reads the row next
  told

vars == <<allowed, turn, row, up, crashes, at, asks, told>>

All == 1..Turns
Set(f, i, v) == [f EXCEPT ![i] = v]

Init ==
  /\ allowed \in BOOLEAN
  /\ turn = [i \in All |-> IF i = 1 THEN "waiting" ELSE "none"]
  /\ row = [i \in All |-> "none"]
  /\ up = TRUE /\ crashes = Crashes
  /\ at = 1 /\ asks = FALSE /\ told = "nothing"

Work(i, from, to) ==
  /\ up /\ turn[i] \in from /\ turn' = Set(turn, i, to)
  /\ UNCHANGED <<allowed, row, up, crashes, at, asks, told>>
Run(i) == Work(i, {"waiting", "owed"}, "running")
Finish(i) == Work(i, {"running"}, "done")
Limit(i) == i < Turns /\ Work(i, {"running"}, "limited")

Keep(i, from, to) ==
  /\ up /\ row[i] = from /\ row' = Set(row, i, to)
  /\ UNCHANGED <<allowed, turn, up, crashes, at, asks, told>>
Plan(i) == turn[i] = "limited" /\ allowed /\ Keep(i, "none", "planned")
Drop(i) == Keep(i, "planned", "dropped")
Send(i) == Keep(i, "planned", "sending")
Save(i) ==
  /\ up /\ row[i] = "sending" /\ turn[i + 1] = "none"
  /\ turn' = Set(turn, i + 1, "waiting")
  /\ UNCHANGED <<allowed, row, up, crashes, at, asks, told>>
Sent(i) == i < Turns /\ turn[i + 1] # "none" /\ Keep(i, "sending", "sent")

Crash ==
  /\ up /\ crashes > 0 /\ crashes' = crashes - 1 /\ up' = FALSE
  /\ turn' = [i \in All |-> IF turn[i] \in {"waiting", "running"} THEN "owed" ELSE turn[i]]
  /\ at' = 1 /\ asks' = FALSE
  /\ UNCHANGED <<allowed, row, told>>
Restart == ~up /\ up' = TRUE /\ UNCHANGED <<allowed, turn, row, crashes, at, asks, told>>

Say(what) == told' = what /\ at' = 1 /\ asks' = FALSE
ReadTurn ==
  /\ up /\ told # "ended" /\ ~asks
  /\ CASE turn[at] = "done" -> Say("ended")
       [] turn[at] = "limited" /\ AsksForContinuation -> asks' = TRUE /\ UNCHANGED <<told, at>>
       [] turn[at] = "limited" -> Say("ended")
       [] turn[at] = "owed" /\ ~WaitsForOwed -> Say("ended")
       [] OTHER -> Say("working")
  /\ UNCHANGED <<allowed, turn, row, up, crashes>>
ReadRow ==
  /\ up /\ asks
  /\ CASE row[at] = "none" /\ allowed /\ PlansFirst ->
            Say("working") /\ row' = Set(row, at, "planned")
       [] row[at] = "planned" -> Say("working") /\ UNCHANGED row
       [] row[at] = "sending" /\ WaitsWhileSent -> Say("working") /\ UNCHANGED row
       [] row[at] = "sent" /\ GoesOnWithIt ->
            at' = at + 1 /\ asks' = FALSE /\ UNCHANGED <<row, told>>
       [] OTHER -> Say("ended") /\ UNCHANGED row
  /\ UNCHANGED <<allowed, turn, up, crashes>>

Next ==
  \/ \E i \in All : Run(i) \/ Finish(i) \/ Limit(i) \/ Plan(i) \/ Drop(i) \/ Send(i)
  \/ \E i \in 1..(Turns - 1) : Save(i) \/ Sent(i)
  \/ Crash \/ Restart \/ ReadTurn \/ ReadRow
Spec ==
  /\ Init /\ [][Next]_vars
  /\ \A i \in All : WF_vars(Run(i)) /\ WF_vars(Finish(i)) /\ WF_vars(Send(i))
  /\ \A i \in 1..(Turns - 1) : WF_vars(Save(i)) /\ WF_vars(Sent(i))
  /\ WF_vars(Restart) /\ WF_vars(ReadTurn) /\ WF_vars(ReadRow)

StillGoesOn(i) ==
  \/ turn[i] \in {"waiting", "running", "owed"}
  \/ row[i] \in {"planned", "sending"}
  \/ turn[i] = "limited" /\ allowed /\ row[i] = "none"
EndedForGood == told = "ended" => \A i \in All : ~StillGoesOn(i)
Tells == <>(told = "ended")
=============================================================================
