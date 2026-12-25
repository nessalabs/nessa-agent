----------------------------- MODULE ThreadKey -----------------------------
VARIABLES saved, turn, began, read, machine, there, session, agent, busy, both, madeFor
vars == <<saved, turn, began, read, machine, there, session, agent, busy, both, madeFor>>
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
  /\ busy = "no"
  /\ both = FALSE
  /\ madeFor = "none"

Save(key) ==
  /\ saved' = key
  /\ UNCHANGED <<turn, began, read, machine, there, session, agent, busy, both, madeFor>>
Remove ==
  /\ saved' = "none"
  /\ UNCHANGED <<turn, began, read, machine, there, session, agent, busy, both, madeFor>>

Start ==
  /\ turn = "none"
  /\ saved # "none"
  /\ turn' = "started"
  /\ began' = saved
  /\ read' = "none"
  /\ UNCHANGED <<saved, machine, there, session, agent, busy, both, madeFor>>
Bring ==
  /\ turn = "started" /\ machine # "up"
  /\ machine' = "up"
  /\ madeFor' = IF machine = "rests" THEN madeFor ELSE IF began = "none" THEN "nothing" ELSE "a message"
  /\ UNCHANGED <<saved, turn, began, read, there, session, agent, busy, both>>
Lend ==
  /\ turn = "started" /\ machine = "up"
  /\ saved # "none"
  /\ read' = saved
  /\ there' = saved
  /\ turn' = "lent"
  /\ UNCHANGED <<saved, began, machine, session, agent, busy, both, madeFor>>
Send ==
  /\ turn = "lent" /\ machine = "up"
  /\ turn' = "running"
  /\ session' = read
  /\ busy = "no"
  /\ agent' = IF session = read /\ agent # "none" THEN agent ELSE there
  /\ busy' = "with this message"
  /\ both' = (busy # "no")
  /\ UNCHANGED <<saved, began, read, machine, there, madeFor>>
End ==
  /\ turn # "none"
  /\ turn' = "none"
  /\ busy' = "no"
  /\ began' = "none" /\ read' = "none"
  /\ UNCHANGED <<saved, machine, there, session, agent, both, madeFor>>
NessaHereStops ==
  /\ turn # "none"
  /\ turn' = "none"
  /\ busy' = IF busy = "no" THEN "no" ELSE "with an earlier message"
  /\ began' = "none" /\ read' = "none"
  /\ UNCHANGED <<saved, machine, there, session, agent, both, madeFor>>
Settle ==
  /\ busy = "with an earlier message"
  /\ busy' = "no"
  /\ UNCHANGED <<saved, turn, began, read, machine, there, session, agent, both, madeFor>>

NessaThereStops ==
  /\ machine = "up"
  /\ there' = "none" /\ agent' = "none" /\ busy' = "no"
  /\ UNCHANGED <<saved, turn, began, read, machine, session, both, madeFor>>
Rest ==
  /\ machine = "up"
  /\ machine' = "rests" /\ there' = "none" /\ agent' = "none" /\ busy' = "no"
  /\ UNCHANGED <<saved, turn, began, read, session, both, madeFor>>
Delete ==
  /\ machine # "none"
  /\ machine' = "none" /\ there' = "none" /\ agent' = "none" /\ busy' = "no" /\ session' = "none"
  /\ UNCHANGED <<saved, turn, began, read, both, madeFor>>

Next ==
  \/ \E key \in Keys : Save(key)
  \/ Remove \/ Start \/ Bring \/ Lend \/ Send \/ End
  \/ NessaHereStops \/ Settle \/ NessaThereStops \/ Rest \/ Delete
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
  /\ busy \in {"no", "with this message", "with an earlier message"}
  /\ both \in BOOLEAN
  /\ madeFor \in {"none", "a message", "nothing"}
NothingWithoutAKey ==
  /\ madeFor # "nothing"
  /\ turn = "running" => read # "none"
ThePickedKeyRuns == turn = "running" => agent \in {read, "none"}
OneAtWork == ~both
GoneWithTheMachine == machine # "up" => there = "none" /\ agent = "none"
=============================================================================
