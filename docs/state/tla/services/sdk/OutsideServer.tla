---------------- MODULE OutsideServer ----------------
\* The outside example's server and the agents of one session, one after the
\* other. `held` is the agent the server keeps, 0 for none. `seen` holds the
\* agents that a request found broken and still has to report. Taking the lock,
\* closing and letting go are one step, because the server does them under one lock.
EXTENDS Naturals, FiniteSets
CONSTANT Most
VARIABLES server, held, agents, seen, store, told, wronged
vars == <<server, held, agents, seen, store, told, wronged>>
Ids == 1..Most
Runs(n) == agents[n] \in {"Up", "Broken"}
Fresh == {n \in Ids : agents[n] = "Never"}
Init ==
  /\ server = "Serving" /\ held = 0 /\ agents = [n \in Ids |-> "Never"]
  /\ seen = {} /\ store = "Open" /\ told = FALSE /\ wronged = FALSE
OpenAgent ==
  /\ server = "Serving" /\ held = 0
  /\ \E n \in Fresh :
       /\ \A older \in Ids : older < n => agents[older] # "Never"
       /\ held' = n /\ agents' = [agents EXCEPT ![n] = "Up"]
  /\ UNCHANGED <<server, seen, store, told, wronged>>
Breaks ==
  /\ \E n \in Ids : agents[n] = "Up" /\ agents' = [agents EXCEPT ![n] = "Broken"]
  /\ UNCHANGED <<server, held, seen, store, told, wronged>>
RequestSees ==
  /\ \E n \in Ids : agents[n] = "Broken" /\ seen' = seen \cup {n}
  /\ UNCHANGED <<server, held, agents, store, told, wronged>>
SameAgent(n) == held = n
Report ==
  /\ \E n \in seen :
       /\ seen' = seen \ {n}
       /\ IF server = "Serving" /\ held # 0 /\ SameAgent(n)
          THEN /\ wronged' = (wronged \/ agents[held] = "Up")
               /\ \/ held' = 0 /\ agents' = [agents EXCEPT ![held] = "Closed"]
                  \/ UNCHANGED <<held, agents>>
          ELSE UNCHANGED <<held, agents, wronged>>
  /\ UNCHANGED <<server, store, told>>
PersonEnds ==
  /\ server = "Serving" /\ held # 0
  /\ \/ held' = 0 /\ agents' = [agents EXCEPT ![held] = "Closed"]
     \/ UNCHANGED <<held, agents>>
  /\ UNCHANGED <<server, seen, store, told, wronged>>
Stop ==
  /\ server = "Serving" /\ server' = "Stopping"
  /\ UNCHANGED <<held, agents, seen, store, told, wronged>>
CloseHeld ==
  /\ server = "Stopping" /\ held # 0 /\ held' = 0
  /\ \/ agents' = [agents EXCEPT ![held] = "Closed"] /\ UNCHANGED told
     \/ told' = TRUE /\ UNCHANGED agents
  /\ UNCHANGED <<server, seen, store, wronged>>
ShutStore ==
  /\ server = "Stopping" /\ held = 0 /\ store = "Open" /\ store' = "Shut"
  /\ UNCHANGED <<server, held, agents, seen, told, wronged>>
Exit ==
  /\ server = "Stopping" /\ store = "Shut" /\ server' = "Stopped"
  /\ UNCHANGED <<held, agents, seen, store, told, wronged>>
Next ==
  \/ OpenAgent \/ Breaks \/ RequestSees \/ Report \/ PersonEnds \/ Stop
  \/ CloseHeld \/ ShutStore \/ Exit
Fairness == WF_vars(CloseHeld) /\ WF_vars(ShutStore) /\ WF_vars(Exit)
Spec == Init /\ [][Next]_vars /\ Fairness

TypeOK ==
  /\ server \in {"Serving", "Stopping", "Stopped"} /\ held \in 0..Most
  /\ agents \in [Ids -> {"Never", "Up", "Broken", "Closed"}]
  /\ seen \subseteq Ids /\ store \in {"Open", "Shut"}
  /\ told \in BOOLEAN /\ wronged \in BOOLEAN
OneAgent == Cardinality({n \in Ids : Runs(n)}) <= 1
NoneIsForgotten == \A n \in Ids : Runs(n) => held = n \/ told
OnlyBrokenIsReported == ~wronged
StoreOutlivesAgents == store = "Shut" => told \/ \A n \in Ids : ~Runs(n)
StopCanFinish == server = "Stopping" => ENABLED (CloseHeld \/ ShutStore \/ Exit)
StopFinishes == (server = "Stopping") ~> (server = "Stopped")
=============================================================================
