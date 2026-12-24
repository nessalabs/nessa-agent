----------------------------- MODULE ThreadKey -----------------------------
VARIABLES saved, turn, began, read, machine, there, session, agent, madeFor
vars == <<saved, turn, began, read, machine, there, session, agent, madeFor>>
Keys == {"first", "second"}

Init ==
  /\ saved = "none"
  /\ turn = "none"
  /\ began = "none"
  /\ read = "none"
  /\ machine = "none"
  /\ there = "none"
  /\ session = "none"
  /\ agent = "none"
  /\ madeFor = "none"

Save(key) ==
  /\ saved' = key
  /\ UNCHANGED <<turn, began, read, machine, there, session, agent, madeFor>>
Remove ==
  /\ saved' = "none"
  /\ UNCHANGED <<turn, began, read, machine, there, session, agent, madeFor>>

Start ==
  /\ turn = "none"
  /\ saved # "none"
  /\ turn' = "started"
  /\ began' = saved
  /\ read' = "none"
  /\ UNCHANGED <<saved, machine, there, session, agent, madeFor>>
Bring ==
  /\ turn = "started" /\ machine # "up"
  /\ machine' = "up"
  /\ madeFor' = IF machine = "rests" THEN madeFor ELSE IF began = "none" THEN "nothing" ELSE "a message"
  /\ UNCHANGED <<saved, turn, began, read, there, session, agent>>
Lend ==
  /\ turn = "started" /\ machine = "up"
  /\ saved # "none"
  /\ read' = saved
  /\ there' = saved
  /\ turn' = "lent"
  /\ UNCHANGED <<saved, began, machine, session, agent, madeFor>>
Send ==
  /\ turn = "lent" /\ machine = "up"
  /\ turn' = "running"
  /\ session' = read
  /\ agent' = IF session = read /\ agent # "none" THEN agent ELSE there
  /\ UNCHANGED <<saved, began, read, machine, there, madeFor>>
End ==
  /\ turn # "none"
  /\ turn' = "none"
  /\ UNCHANGED <<saved, began, read, machine, there, session, agent, madeFor>>

NessaThereStops ==
  /\ machine = "up"
  /\ there' = "none" /\ agent' = "none"
  /\ UNCHANGED <<saved, turn, began, read, machine, session, madeFor>>
Rest ==
  /\ machine = "up"
  /\ machine' = "rests" /\ there' = "none" /\ agent' = "none"
  /\ UNCHANGED <<saved, turn, began, read, session, madeFor>>
Delete ==
  /\ machine # "none"
  /\ machine' = "none" /\ there' = "none" /\ agent' = "none" /\ session' = "none"
  /\ UNCHANGED <<saved, turn, began, read, madeFor>>

Next ==
  \/ \E key \in Keys : Save(key)
  \/ Remove \/ Start \/ Bring \/ Lend \/ Send \/ End
  \/ NessaThereStops \/ Rest \/ Delete
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ saved \in Keys \cup {"none"}
  /\ turn \in {"none", "started", "lent", "running"}
  /\ began \in Keys \cup {"none"}
  /\ read \in Keys \cup {"none"}
  /\ machine \in {"none", "up", "rests"}
  /\ there \in Keys \cup {"none"}
  /\ session \in Keys \cup {"none"}
  /\ agent \in Keys \cup {"none"}
  /\ madeFor \in {"none", "a message", "nothing"}
NothingWithoutAKey ==
  /\ madeFor # "nothing"
  /\ turn = "running" => read # "none"
ThePickedKeyRuns == turn = "running" => agent \in {read, "none"}
GoneWithTheMachine == machine # "up" => there = "none" /\ agent = "none"
=============================================================================
