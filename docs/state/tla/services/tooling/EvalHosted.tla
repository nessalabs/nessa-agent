---- MODULE EvalHosted ----
EXTENDS FiniteSets

CONSTANTS P

VARIABLES phase, idp, gateway, directory, synced, issued, windows, verdict, slipped

vars == <<phase, idp, gateway, directory, synced, issued, windows, verdict>>

TypeOK ==
  /\ phase \in {"preparing", "starting", "provisioning", "checking", "ending", "done"}
  /\ idp \in {"down", "up"}
  /\ gateway \in {"down", "up"}
  /\ directory \subseteq P
  /\ synced \subseteq P
  /\ issued \subseteq P
  /\ windows \subseteq P
  /\ verdict \in {"none", "pass", "fail", "couldNotStart"}

Init ==
  /\ phase = "preparing"
  /\ idp = "down"
  /\ gateway = "down"
  /\ directory = {}
  /\ synced = {}
  /\ issued = {}
  /\ windows = {}
  /\ verdict = "none"
  /\ slipped = {}

StartIdp ==
  /\ phase = "preparing"
  /\ idp = "down"
  /\ idp' = "up"
  /\ phase' = "starting"
  /\ UNCHANGED <<gateway, directory, synced, issued, windows, verdict>>

PrepareFail ==
  /\ phase = "preparing"
  /\ phase' = "ending"
  /\ verdict' = "couldNotStart"
  /\ UNCHANGED <<idp, gateway, directory, synced, issued, windows>>

StartGateway ==
  /\ phase = "starting"
  /\ idp = "up"
  /\ gateway = "down"
  /\ gateway' = "up"
  /\ phase' = "provisioning"
  /\ UNCHANGED <<idp, directory, synced, issued, windows, verdict>>

GatewayFailStart ==
  /\ phase = "starting"
  /\ gateway' = "down"
  /\ phase' = "ending"
  /\ verdict' = "couldNotStart"
  /\ UNCHANGED <<idp, directory, synced, issued, windows>>

AddMember(p) ==
  /\ phase = "provisioning"
  /\ p \notin directory
  /\ directory' = directory \cup {p}
  /\ UNCHANGED <<phase, idp, gateway, synced, issued, windows, verdict>>

SyncMember(p) ==
  /\ phase = "provisioning"
  /\ p \in directory
  /\ p \notin synced
  /\ synced' = synced \cup {p}
  /\ UNCHANGED <<phase, idp, gateway, directory, issued, windows, verdict>>

IssueHosted(p) ==
  /\ phase = "provisioning"
  /\ p \in synced
  /\ p \notin issued
  /\ issued' = issued \cup {p}
  /\ UNCHANGED <<phase, idp, gateway, directory, synced, windows, verdict>>

ProvisionFail ==
  /\ phase = "provisioning"
  /\ phase' = "ending"
  /\ verdict' = "couldNotStart"
  /\ UNCHANGED <<idp, gateway, directory, synced, issued, windows>>

BeginCheck ==
  /\ phase = "provisioning"
  /\ issued = P
  /\ phase' = "checking"
  /\ UNCHANGED <<idp, gateway, directory, synced, issued, windows, verdict>>

OpenWindow(p) ==
  /\ phase = "checking"
  /\ gateway = "up"
  /\ p \in issued
  /\ p \notin windows
  /\ windows' = windows \cup {p}
  /\ UNCHANGED <<phase, idp, gateway, directory, synced, issued, verdict>>

CloseWindow(p) ==
  /\ phase = "checking"
  /\ p \in windows
  /\ windows' = windows \ {p}
  /\ UNCHANGED <<phase, idp, gateway, directory, synced, issued, verdict>>

RestartGateway ==
  /\ phase = "checking"
  /\ gateway = "up"
  /\ gateway' = "down"
  /\ UNCHANGED <<phase, idp, directory, synced, issued, windows, verdict>>

GatewayBack ==
  /\ phase = "checking"
  /\ gateway = "down"
  /\ idp = "up"
  /\ gateway' = "up"
  /\ UNCHANGED <<phase, idp, directory, synced, issued, windows, verdict>>

EndCheck(v) ==
  /\ phase = "checking"
  /\ phase' = "ending"
  /\ verdict' = v
  /\ UNCHANGED <<idp, gateway, directory, synced, issued, windows>>

CloseWindowsOnStop ==
  /\ phase = "ending"
  /\ windows # {}
  /\ windows' = {}
  /\ UNCHANGED <<phase, idp, gateway, directory, synced, issued, verdict>>

StopGateway ==
  /\ phase = "ending"
  /\ windows = {}
  /\ gateway = "up"
  /\ gateway' = "down"
  /\ UNCHANGED <<phase, idp, directory, synced, issued, windows, verdict>>

CloseIdp ==
  /\ phase = "ending"
  /\ windows = {}
  /\ gateway = "down"
  /\ idp = "up"
  /\ idp' = "down"
  /\ UNCHANGED <<phase, gateway, directory, synced, issued, windows, verdict>>

Finish ==
  /\ phase = "ending"
  /\ windows = {}
  /\ gateway = "down"
  /\ idp = "down"
  /\ phase' = "done"
  /\ UNCHANGED <<idp, gateway, directory, synced, issued, windows, verdict>>

Step ==
  \/ StartIdp
  \/ PrepareFail
  \/ StartGateway
  \/ GatewayFailStart
  \/ \E p \in P : AddMember(p) \/ SyncMember(p) \/ IssueHosted(p) \/ OpenWindow(p) \/ CloseWindow(p)
  \/ ProvisionFail
  \/ BeginCheck
  \/ RestartGateway
  \/ GatewayBack
  \/ \E v \in {"pass", "fail"} : EndCheck(v)
  \/ CloseWindowsOnStop
  \/ StopGateway
  \/ CloseIdp
  \/ Finish

CheckOnlyOnceProvisionedStep ==
  (phase # "checking" /\ phase' = "checking") => (issued' = P /\ idp' = "up" /\ gateway' = "up")

WindowOpensOnlyForIssuedStep ==
  \A p \in P : (p \notin windows /\ p \in windows') => (phase = "checking" /\ p \in issued)

WindowsCloseBeforeGatewayStep ==
  (phase = "ending" /\ gateway = "up" /\ gateway' = "down") => windows = {}

Slips ==
  (IF CheckOnlyOnceProvisionedStep THEN {} ELSE {"CheckOnlyOnceProvisioned"})
  \cup (IF WindowOpensOnlyForIssuedStep THEN {} ELSE {"WindowOpensOnlyForIssued"})
  \cup (IF WindowsCloseBeforeGatewayStep THEN {} ELSE {"WindowsCloseBeforeGateway"})

Next == Step /\ slipped' = slipped \cup Slips

Spec == Init /\ [][Next]_<<vars, slipped>>
  /\ WF_vars(StartIdp)
  /\ WF_vars(StartGateway)
  /\ \A p \in P : WF_vars(AddMember(p)) /\ WF_vars(SyncMember(p)) /\ WF_vars(IssueHosted(p))
  /\ WF_vars(BeginCheck)
  /\ WF_vars(\E v \in {"pass", "fail"} : EndCheck(v))
  /\ WF_vars(CloseWindowsOnStop)
  /\ WF_vars(StopGateway)
  /\ WF_vars(CloseIdp)
  /\ WF_vars(Finish)

GatewayNeedsIdp == gateway = "up" => idp = "up"
IssuedSyncedInDirectory == issued \subseteq synced /\ synced \subseteq directory
CheckOnlyOnceProvisioned == "CheckOnlyOnceProvisioned" \notin slipped
WindowOpensOnlyForIssued == "WindowOpensOnlyForIssued" \notin slipped
WindowsCloseBeforeGateway == "WindowsCloseBeforeGateway" \notin slipped
NothingLeftUpAtDone == phase = "done" => (idp = "down" /\ gateway = "down" /\ windows = {})
NoDeadEnd == phase # "done" => ENABLED Step
AlwaysEnds == <>(phase = "done")
====
