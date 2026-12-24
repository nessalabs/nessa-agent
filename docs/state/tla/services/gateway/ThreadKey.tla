----------------------------- MODULE ThreadKey -----------------------------
VARIABLES saved, turn, read, machine, there, ranOn, madeFor
vars == <<saved, turn, read, machine, there, ranOn, madeFor>>
Keys == {"first", "second"}

Init ==
  /\ saved = "none"
  /\ turn = "none"
  /\ read = "none"
  /\ machine = "none"
  /\ there = "none"
  /\ ranOn = "none"
  /\ madeFor = "none"

Save(key) ==
  /\ saved' = key
  /\ UNCHANGED <<turn, read, machine, there, ranOn, madeFor>>
Remove ==
  /\ saved' = "none"
  /\ UNCHANGED <<turn, read, machine, there, ranOn, madeFor>>

Start ==
  /\ turn = "none"
  /\ saved # "none"
  /\ turn' = "started"
  /\ read' = saved
  /\ ranOn' = "none"
  /\ UNCHANGED <<saved, machine, there, madeFor>>
Bring ==
  /\ turn = "started" /\ machine # "up"
  /\ machine' = "up"
  /\ madeFor' = IF machine = "rests" THEN madeFor ELSE IF read = "none" THEN "nothing" ELSE "a key"
  /\ UNCHANGED <<saved, turn, read, there, ranOn>>
Lend ==
  /\ turn = "started" /\ machine = "up"
  /\ there' = read
  /\ turn' = "lent"
  /\ UNCHANGED <<saved, read, machine, ranOn, madeFor>>
Send ==
  /\ turn = "lent" /\ machine = "up"
  /\ turn' = "running"
  /\ ranOn' = there
  /\ UNCHANGED <<saved, read, machine, there, madeFor>>
End ==
  /\ turn # "none"
  /\ turn' = "none"
  /\ UNCHANGED <<saved, read, machine, there, ranOn, madeFor>>

NessaThereStops ==
  /\ machine = "up"
  /\ there' = "none"
  /\ UNCHANGED <<saved, turn, read, machine, ranOn, madeFor>>
Rest ==
  /\ machine = "up"
  /\ machine' = "rests" /\ there' = "none"
  /\ UNCHANGED <<saved, turn, read, ranOn, madeFor>>
Delete ==
  /\ machine # "none"
  /\ machine' = "none" /\ there' = "none"
  /\ UNCHANGED <<saved, turn, read, ranOn, madeFor>>

Next ==
  \/ \E key \in Keys : Save(key)
  \/ Remove \/ Start \/ Bring \/ Lend \/ Send \/ End
  \/ NessaThereStops \/ Rest \/ Delete
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ saved \in Keys \cup {"none"}
  /\ turn \in {"none", "started", "lent", "running"}
  /\ read \in Keys \cup {"none"}
  /\ machine \in {"none", "up", "rests"}
  /\ there \in Keys \cup {"none"}
  /\ ranOn \in Keys \cup {"none"}
  /\ madeFor \in {"none", "nothing", "a key"}
NothingWithoutAKey == madeFor # "nothing"
ThePickedKeyRuns == turn = "running" => ranOn \in {read, "none"}
GoneWithTheMachine == machine # "up" => there = "none"
=============================================================================
