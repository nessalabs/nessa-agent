---- MODULE PersonClients ----
EXTENDS Naturals, FiniteSets
CONSTANTS People, Ids, MaxExits

VARIABLES conn, cached, inc, up, exits, phase, slipped

vars == <<conn, cached, inc, up, exits, phase>>

None == 0
Live(i) == conn[i].st \in {"connecting", "open"}

TypeOK ==
  /\ conn \in [Ids -> [p : People \cup {"none"}, inc : 0..(MaxExits + 1), st : {"free", "connecting", "open", "closed"}]]
  /\ cached \in [People -> Ids \cup {None}]
  /\ inc \in 1..(MaxExits + 1)
  /\ up \in BOOLEAN
  /\ exits \in 0..MaxExits
  /\ phase \in {"running", "stopping", "done"}

Init ==
  /\ conn = [i \in Ids |-> [p |-> "none", inc |-> 0, st |-> "free"]]
  /\ cached = [p \in People |-> None]
  /\ inc = 1
  /\ up = TRUE
  /\ exits = 0
  /\ phase = "running"
  /\ slipped = {}

Current(p) ==
  /\ cached[p] # None
  /\ conn[cached[p]].inc = inc
  /\ Live(cached[p])

Ask(p) ==
  /\ phase = "running"
  /\ ~Current(p)
  /\ \E i \in Ids :
       /\ conn[i].st = "free"
       /\ conn' = [conn EXCEPT ![i] = [p |-> p, inc |-> inc, st |-> "connecting"]]
       /\ cached' = [cached EXCEPT ![p] = i]
  /\ UNCHANGED <<inc, up, exits, phase, slipped>>

ConnectFails(i) ==
  /\ conn[i].st = "connecting"
  /\ (~up \/ conn[i].inc # inc)
  /\ conn' = [conn EXCEPT ![i].st = "closed"]
  /\ UNCHANGED <<cached, inc, up, exits, phase, slipped>>

ConnectDone(i) ==
  /\ conn[i].st = "connecting"
  /\ up
  /\ IF phase = "running" /\ conn[i].inc = inc
     THEN /\ conn' = [conn EXCEPT ![i].st = "open"]
          /\ slipped' = slipped \cup (IF conn[i].inc # inc THEN {"NoStaleHandout"} ELSE {})
     ELSE /\ conn' = [conn EXCEPT ![i].st = "closed"]
          /\ UNCHANGED slipped
  /\ UNCHANGED <<cached, inc, up, exits, phase>>

GatewayExits ==
  /\ phase = "running"
  /\ up
  /\ exits < MaxExits
  /\ up' = FALSE
  /\ exits' = exits + 1
  /\ inc' = inc + 1
  /\ conn' = [i \in Ids |-> IF conn[i].st = "open" THEN [conn[i] EXCEPT !.st = "closed"] ELSE conn[i]]
  /\ cached' = [p \in People |-> None]
  /\ UNCHANGED <<phase, slipped>>

GatewayUp ==
  /\ ~up
  /\ up' = TRUE
  /\ UNCHANGED <<conn, cached, inc, exits, phase, slipped>>

Stop ==
  /\ phase = "running"
  /\ phase' = "stopping"
  /\ conn' = [i \in Ids |-> IF conn[i].st = "open" THEN [conn[i] EXCEPT !.st = "closed"] ELSE conn[i]]
  /\ cached' = [p \in People |-> None]
  /\ UNCHANGED <<inc, up, exits, slipped>>

Finish ==
  /\ phase = "stopping"
  /\ \A i \in Ids : ~Live(i)
  /\ phase' = "done"
  /\ UNCHANGED <<conn, cached, inc, up, exits, slipped>>

Next ==
  \/ \E p \in People : Ask(p)
  \/ \E i \in Ids : ConnectFails(i) \/ ConnectDone(i)
  \/ GatewayExits
  \/ GatewayUp
  \/ Stop
  \/ Finish

Spec ==
  /\ Init
  /\ [][Next]_<<vars, slipped>>
  /\ WF_<<vars, slipped>>(GatewayUp)
  /\ \A i \in Ids : WF_<<vars, slipped>>(ConnectFails(i) \/ ConnectDone(i))
  /\ WF_<<vars, slipped>>(Stop)
  /\ WF_<<vars, slipped>>(Finish)

NoStaleHandout == "NoStaleHandout" \notin slipped

OldClientsClosed == \A i \in Ids : conn[i].st = "open" => conn[i].inc = inc

OneClientPerPerson ==
  \A p \in People :
    Cardinality({i \in Ids : conn[i].p = p /\ conn[i].inc = inc /\ Live(i)}) <= 1

OpenOnlyWhileRunning == \A i \in Ids : conn[i].st = "open" => phase = "running"

NothingOpenAtDone == phase = "done" => \A i \in Ids : ~Live(i)

NoDeadEnd == phase # "done" => ENABLED Next

AlwaysEnds == <>(phase = "done")
====
