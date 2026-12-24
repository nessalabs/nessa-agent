---------------- MODULE OutsideServer ----------------
\* The outside example's server and the agents of one session, one after the
\* other. `held` is the agent the server keeps, 0 for none. `using` holds the agents
\* that some request still uses, and `seen` those that a request found broken and
\* still has to report. A session opens again only when nobody uses its old agent.
\* While a closed agent is still held, the server has the lock and waits for that,
\* so nothing else that needs the lock happens.
EXTENDS Naturals, FiniteSets
CONSTANT Most
VARIABLES server, held, agents, using, seen, store, told, wronged
vars == <<server, held, agents, using, seen, store, told, wronged>>
Ids == 1..Most
LetsGo == held # 0 /\ agents[held] = "Closed"
Runs(n) == agents[n] \in {"Up", "Broken"}
Fresh == {n \in Ids : agents[n] = "Never"}
Init ==
  /\ server = "Serving" /\ held = 0 /\ agents = [n \in Ids |-> "Never"]
  /\ using = {} /\ seen = {} /\ store = "Open" /\ told = FALSE /\ wronged = FALSE
OpenAgent ==
  /\ server = "Serving" /\ held = 0
  /\ \E n \in Fresh :
       /\ \A older \in Ids : older < n => agents[older] # "Never"
       /\ held' = n /\ agents' = [agents EXCEPT ![n] = "Up"] /\ using' = using \cup {n}
  /\ UNCHANGED <<server, seen, store, told, wronged>>
RequestTakes ==
  /\ server = "Serving" /\ held # 0 /\ ~LetsGo /\ using' = using \cup {held}
  /\ UNCHANGED <<server, held, agents, seen, store, told, wronged>>
RequestEnds ==
  /\ \E n \in using : using' = using \ {n}
  /\ UNCHANGED <<server, held, agents, seen, store, told, wronged>>
Breaks ==
  /\ \E n \in Ids : agents[n] = "Up" /\ agents' = [agents EXCEPT ![n] = "Broken"]
  /\ UNCHANGED <<server, held, using, seen, store, told, wronged>>
LastUserLeaves(n) == using' = using \ {n} \/ UNCHANGED using
RequestSees ==
  /\ \E n \in using :
       agents[n] \in {"Broken", "Closed"} /\ seen' = seen \cup {n} /\ LastUserLeaves(n)
  /\ UNCHANGED <<server, held, agents, store, told, wronged>>
SameAgent(n) == held = n
Closes == agents' = [agents EXCEPT ![held] = "Closed"] \/ UNCHANGED agents
Report ==
  /\ ~LetsGo
  /\ \E n \in seen :
       /\ seen' = seen \ {n}
       /\ IF server = "Serving" /\ held # 0 /\ SameAgent(n)
          THEN /\ wronged' = (wronged \/ agents[held] = "Up")
               /\ Closes
          ELSE UNCHANGED <<agents, wronged>>
  /\ UNCHANGED <<server, held, using, store, told>>
PersonEnds ==
  /\ server = "Serving" /\ held # 0 /\ ~LetsGo /\ Closes
  /\ UNCHANGED <<server, held, using, seen, store, told, wronged>>
LetGo ==
  /\ LetsGo /\ held \notin using /\ held' = 0
  /\ UNCHANGED <<server, agents, using, seen, store, told, wronged>>
Stop ==
  /\ server = "Serving" /\ ~LetsGo /\ server' = "Stopping"
  /\ UNCHANGED <<held, agents, using, seen, store, told, wronged>>
CloseHeld ==
  /\ server = "Stopping" /\ held # 0 /\ held' = 0
  /\ \/ agents' = [agents EXCEPT ![held] = "Closed"] /\ UNCHANGED told
     \/ told' = TRUE /\ UNCHANGED agents
  /\ UNCHANGED <<server, using, seen, store, wronged>>
ShutStore ==
  /\ server = "Stopping" /\ held = 0 /\ store = "Open" /\ store' = "Shut"
  /\ UNCHANGED <<server, held, agents, using, seen, told, wronged>>
Exit ==
  /\ server = "Stopping" /\ store = "Shut" /\ server' = "Stopped"
  /\ UNCHANGED <<held, agents, using, seen, store, told, wronged>>
Next ==
  \/ OpenAgent \/ RequestTakes \/ RequestEnds \/ Breaks \/ RequestSees \/ Report \/ PersonEnds \/ LetGo
  \/ Stop \/ CloseHeld \/ ShutStore \/ Exit
Fairness ==
  /\ WF_vars(LetGo) /\ \A n \in Ids : SF_vars(n \in using /\ using' = using \ {n} /\ RequestEnds)
  /\ WF_vars(CloseHeld) /\ WF_vars(ShutStore) /\ WF_vars(Exit)
Spec == Init /\ [][Next]_vars /\ Fairness

TypeOK ==
  /\ server \in {"Serving", "Stopping", "Stopped"} /\ held \in 0..Most
  /\ agents \in [Ids -> {"Never", "Up", "Broken", "Closed"}]
  /\ using \subseteq Ids /\ seen \subseteq Ids /\ store \in {"Open", "Shut"}
  /\ told \in BOOLEAN /\ wronged \in BOOLEAN
OneAgent == Cardinality({n \in Ids : Runs(n)}) <= 1
SessionIsFree == \A n \in using : held # 0 /\ agents[n] = "Closed" => held = n
NoneIsForgotten == \A n \in Ids : Runs(n) => held = n \/ told
OnlyBrokenIsReported == ~wronged
StoreOutlivesAgents == store = "Shut" => told \/ \A n \in Ids : ~Runs(n)
StopCanFinish == server = "Stopping" => ENABLED (CloseHeld \/ ShutStore \/ Exit)
LettingGoCanFinish == LetsGo => ENABLED (RequestEnds \/ LetGo)
LettingGoFinishes == LetsGo ~> held = 0
StopFinishes == (server = "Stopping") ~> (server = "Stopped")
=============================================================================
