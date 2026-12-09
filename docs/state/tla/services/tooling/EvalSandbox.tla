---- MODULE EvalSandbox ----
EXTENDS FiniteSets

CONSTANTS S

VARIABLES phase, bridge, gateway, runners, verdict, slipped

vars == <<phase, bridge, gateway, runners, verdict>>

TypeOK ==
  /\ phase \in {"preparing", "starting", "checking", "ending", "done"}
  /\ bridge \in {"down", "up"}
  /\ gateway \in {"down", "up"}
  /\ runners \subseteq S
  /\ verdict \in {"none", "pass", "fail", "couldNotStart"}

Init ==
  /\ phase = "preparing"
  /\ bridge = "down"
  /\ gateway = "down"
  /\ runners = {}
  /\ verdict = "none"
  /\ slipped = {}

StartBridge ==
  /\ phase = "preparing"
  /\ bridge = "down"
  /\ bridge' = "up"
  /\ phase' = "starting"
  /\ UNCHANGED <<gateway, runners, verdict>>

PrepareFail ==
  /\ phase = "preparing"
  /\ phase' = "ending"
  /\ verdict' = "couldNotStart"
  /\ UNCHANGED <<bridge, gateway, runners>>

StartGateway ==
  /\ phase = "starting"
  /\ bridge = "up"
  /\ gateway = "down"
  /\ gateway' = "up"
  /\ phase' = "checking"
  /\ UNCHANGED <<bridge, runners, verdict>>

GatewayFailStart ==
  /\ phase = "starting"
  /\ phase' = "ending"
  /\ verdict' = "couldNotStart"
  /\ UNCHANGED <<bridge, gateway, runners>>

SpawnRunner(s) ==
  /\ phase = "checking"
  /\ gateway = "up"
  /\ bridge = "up"
  /\ s \notin runners
  /\ runners' = runners \cup {s}
  /\ UNCHANGED <<phase, bridge, gateway, verdict>>

StopRunner(s) ==
  /\ phase = "checking"
  /\ s \in runners
  /\ runners' = runners \ {s}
  /\ UNCHANGED <<phase, bridge, gateway, verdict>>

KillGateway ==
  /\ phase = "checking"
  /\ gateway = "up"
  /\ gateway' = "down"
  /\ UNCHANGED <<phase, bridge, runners, verdict>>

GatewayBack ==
  /\ phase = "checking"
  /\ gateway = "down"
  /\ bridge = "up"
  /\ gateway' = "up"
  /\ UNCHANGED <<phase, bridge, runners, verdict>>

EndCheck(v) ==
  /\ phase = "checking"
  /\ phase' = "ending"
  /\ verdict' = v
  /\ UNCHANGED <<bridge, gateway, runners>>

StopGateway ==
  /\ phase = "ending"
  /\ gateway = "up"
  /\ gateway' = "down"
  /\ UNCHANGED <<phase, bridge, runners, verdict>>

ReapRunners ==
  /\ phase = "ending"
  /\ gateway = "down"
  /\ runners # {}
  /\ runners' = {}
  /\ UNCHANGED <<phase, bridge, gateway, verdict>>

CloseBridge ==
  /\ phase = "ending"
  /\ gateway = "down"
  /\ runners = {}
  /\ bridge = "up"
  /\ bridge' = "down"
  /\ UNCHANGED <<phase, gateway, runners, verdict>>

Finish ==
  /\ phase = "ending"
  /\ gateway = "down"
  /\ runners = {}
  /\ bridge = "down"
  /\ phase' = "done"
  /\ UNCHANGED <<bridge, gateway, runners, verdict>>

Step ==
  \/ StartBridge
  \/ PrepareFail
  \/ StartGateway
  \/ GatewayFailStart
  \/ \E s \in S : SpawnRunner(s) \/ StopRunner(s)
  \/ KillGateway
  \/ GatewayBack
  \/ \E v \in {"pass", "fail"} : EndCheck(v)
  \/ StopGateway
  \/ ReapRunners
  \/ CloseBridge
  \/ Finish

CheckOnlyWhenReadyStep ==
  (phase # "checking" /\ phase' = "checking") => (bridge' = "up" /\ gateway' = "up")

BridgeClosesLastStep ==
  (bridge = "up" /\ bridge' = "down") => (gateway' = "down" /\ runners' = {})

Slips ==
  (IF CheckOnlyWhenReadyStep THEN {} ELSE {"CheckOnlyWhenReady"})
  \cup (IF BridgeClosesLastStep THEN {} ELSE {"BridgeClosesLast"})

Next == Step /\ slipped' = slipped \cup Slips

Spec == Init /\ [][Next]_<<vars, slipped>>
  /\ WF_vars(StartBridge)
  /\ WF_vars(StartGateway)
  /\ WF_vars(\E v \in {"pass", "fail"} : EndCheck(v))
  /\ WF_vars(StopGateway)
  /\ WF_vars(ReapRunners)
  /\ WF_vars(CloseBridge)
  /\ WF_vars(Finish)

GatewayNeedsBridge == gateway = "up" => bridge = "up"
RunnersNeedBridge == runners # {} => bridge = "up"
CheckOnlyWhenReady == "CheckOnlyWhenReady" \notin slipped
BridgeClosesLast == "BridgeClosesLast" \notin slipped
NothingLeftUpAtDone == phase = "done" => (bridge = "down" /\ gateway = "down" /\ runners = {})
NoDeadEnd == phase # "done" => ENABLED Step
AlwaysEnds == <>(phase = "done")
====
