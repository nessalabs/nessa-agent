---- MODULE EvalCells ----
EXTENDS FiniteSets

CONSTANTS D

VARIABLES phase, cell, tenancy, gateways, verdict, slipped

vars == <<phase, cell, tenancy, gateways, verdict>>

TypeOK ==
  /\ phase \in {"preparing", "starting", "checking", "ending", "done"}
  /\ cell \in {"down", "up"}
  /\ tenancy \in [D -> {"none", "serving", "suspended", "gone"}]
  /\ gateways \subseteq D
  /\ verdict \in {"none", "pass", "fail", "couldNotStart"}

Init ==
  /\ phase = "preparing"
  /\ cell = "down"
  /\ tenancy = [d \in D |-> "none"]
  /\ gateways = {}
  /\ verdict = "none"
  /\ slipped = {}

PrepareDone ==
  /\ phase = "preparing"
  /\ phase' = "starting"
  /\ UNCHANGED <<cell, tenancy, gateways, verdict>>

PrepareFail ==
  /\ phase = "preparing"
  /\ phase' = "ending"
  /\ verdict' = "couldNotStart"
  /\ UNCHANGED <<cell, tenancy, gateways>>

StartCell ==
  /\ phase = "starting"
  /\ cell = "down"
  /\ cell' = "up"
  /\ phase' = "checking"
  /\ UNCHANGED <<tenancy, gateways, verdict>>

CellFailStart ==
  /\ phase = "starting"
  /\ phase' = "ending"
  /\ verdict' = "couldNotStart"
  /\ UNCHANGED <<cell, tenancy, gateways>>

PutTenancy(d, state) ==
  /\ phase = "checking"
  /\ cell = "up"
  /\ state \in {"serving", "suspended", "gone"}
  /\ tenancy[d] # state
  /\ tenancy' = [tenancy EXCEPT ![d] = state]
  /\ gateways' = IF state # "serving" THEN gateways \ {d} ELSE gateways
  /\ UNCHANGED <<phase, cell, verdict>>

SpawnTenantGateway(d) ==
  /\ phase = "checking"
  /\ cell = "up"
  /\ tenancy[d] = "serving"
  /\ d \notin gateways
  /\ gateways' = gateways \cup {d}
  /\ UNCHANGED <<phase, cell, tenancy, verdict>>

RestartCell ==
  /\ phase = "checking"
  /\ cell = "up"
  /\ cell' = "down"
  /\ gateways' = {}
  /\ UNCHANGED <<phase, tenancy, verdict>>

CellBack ==
  /\ phase = "checking"
  /\ cell = "down"
  /\ cell' = "up"
  /\ UNCHANGED <<phase, tenancy, gateways, verdict>>

EndCheck(v) ==
  /\ phase = "checking"
  /\ phase' = "ending"
  /\ verdict' = v
  /\ UNCHANGED <<cell, tenancy, gateways>>

StopCell ==
  /\ phase = "ending"
  /\ cell = "up"
  /\ cell' = "down"
  /\ gateways' = {}
  /\ UNCHANGED <<phase, tenancy, verdict>>

Finish ==
  /\ phase = "ending"
  /\ cell = "down"
  /\ gateways = {}
  /\ phase' = "done"
  /\ UNCHANGED <<cell, tenancy, gateways, verdict>>

Step ==
  \/ PrepareDone
  \/ PrepareFail
  \/ StartCell
  \/ CellFailStart
  \/ \E d \in D : (\E s \in {"serving", "suspended", "gone"} : PutTenancy(d, s)) \/ SpawnTenantGateway(d)
  \/ RestartCell
  \/ CellBack
  \/ \E v \in {"pass", "fail"} : EndCheck(v)
  \/ StopCell
  \/ Finish

CheckOnlyWhenCellUpStep ==
  (phase # "checking" /\ phase' = "checking") => cell' = "up"

SpawnRequiresServingTenancyStep ==
  \A d \in D : (d \notin gateways /\ d \in gateways') => (cell = "up" /\ tenancy[d] = "serving")

Slips ==
  (IF CheckOnlyWhenCellUpStep THEN {} ELSE {"CheckOnlyWhenCellUp"})
  \cup (IF SpawnRequiresServingTenancyStep THEN {} ELSE {"SpawnRequiresServingTenancy"})

Next == Step /\ slipped' = slipped \cup Slips

Spec == Init /\ [][Next]_<<vars, slipped>>
  /\ WF_vars(PrepareDone)
  /\ WF_vars(StartCell)
  /\ WF_vars(\E v \in {"pass", "fail"} : EndCheck(v))
  /\ WF_vars(StopCell)
  /\ WF_vars(Finish)

GatewaysNeedCell == gateways # {} => cell = "up"
CheckOnlyWhenCellUp == "CheckOnlyWhenCellUp" \notin slipped
SpawnRequiresServingTenancy == "SpawnRequiresServingTenancy" \notin slipped
NothingLeftUpAtDone == phase = "done" => (cell = "down" /\ gateways = {})
NoDeadEnd == phase # "done" => ENABLED Step
AlwaysEnds == <>(phase = "done")
====
