---- MODULE EvalPair ----
EXTENDS Naturals, FiniteSets

CONSTANTS R

VARIABLES phase, up, link, role, crashed, deposed, verdict, paused, stalled, starved, slipped

vars == <<phase, up, link, role, crashed, deposed, verdict, paused, stalled, starved>>

Frozen == <<paused, stalled, starved>>

Leaders == {r \in R : role[r] = "leader"}

TypeOK ==
  /\ phase \in {"starting", "checking", "ending", "done"}
  /\ up \in [R -> BOOLEAN]
  /\ link \in [R -> {"open", "cut"}]
  /\ role \in [R -> {"none", "leader", "standby"}]
  /\ crashed \in BOOLEAN
  /\ deposed \subseteq R
  /\ verdict \in {"none", "pass", "fail", "couldNotStart"}
  /\ paused \in [R -> BOOLEAN]
  /\ stalled \subseteq R
  /\ starved \subseteq R

Init ==
  /\ phase = "starting"
  /\ up = [r \in R |-> FALSE]
  /\ link = [r \in R |-> "open"]
  /\ role = [r \in R |-> "none"]
  /\ crashed = FALSE
  /\ deposed = {}
  /\ verdict = "none"
  /\ paused = [r \in R |-> FALSE]
  /\ stalled = {}
  /\ starved = {}
  /\ slipped = {}

Start(r) ==
  /\ phase = "starting"
  /\ ~up[r]
  /\ up' = [up EXCEPT ![r] = TRUE]
  /\ role' = [role EXCEPT ![r] = "standby"]
  /\ UNCHANGED <<phase, link, crashed, deposed, verdict>>
  /\ UNCHANGED Frozen

DieDuringStart(r) ==
  /\ phase = "starting"
  /\ up[r]
  /\ up' = [up EXCEPT ![r] = FALSE]
  /\ role' = [role EXCEPT ![r] = "none"]
  /\ phase' = "ending"
  /\ verdict' = "couldNotStart"
  /\ UNCHANGED <<link, crashed, deposed>>
  /\ UNCHANGED Frozen

Elect(r) ==
  /\ phase = "starting"
  /\ up[r]
  /\ link[r] = "open"
  /\ role[r] = "standby"
  /\ Leaders = {}
  /\ role' = [role EXCEPT ![r] = "leader"]
  /\ UNCHANGED <<phase, up, link, crashed, deposed, verdict>>
  /\ UNCHANGED Frozen

BeginCheck ==
  /\ phase = "starting"
  /\ \A r \in R : up[r]
  /\ Cardinality(Leaders) = 1
  /\ phase' = "checking"
  /\ UNCHANGED <<up, link, role, crashed, deposed, verdict>>
  /\ UNCHANGED Frozen

Cut(r) ==
  /\ phase = "checking"
  /\ up[r]
  /\ link[r] = "open"
  /\ link' = [link EXCEPT ![r] = "cut"]
  /\ role' = [role EXCEPT ![r] = IF role[r] = "leader" THEN "standby" ELSE role[r]]
  /\ starved' = starved \cup {r}
  /\ UNCHANGED <<phase, up, crashed, deposed, verdict, paused, stalled>>

Pause(r) ==
  /\ phase = "checking"
  /\ up[r]
  /\ ~paused[r]
  /\ paused' = [paused EXCEPT ![r] = TRUE]
  /\ stalled' = stalled \cup {r}
  /\ role' = [role EXCEPT ![r] = IF @ = "leader" THEN "standby" ELSE @]
  /\ starved' = starved \cup {r}
  /\ UNCHANGED <<phase, up, link, crashed, deposed, verdict>>

Resume(r) ==
  /\ phase = "checking"
  /\ paused[r]
  /\ paused' = [paused EXCEPT ![r] = FALSE]
  /\ UNCHANGED <<phase, up, link, role, crashed, deposed, verdict, stalled, starved>>

TakeLead(r) ==
  /\ phase = "checking"
  /\ up[r]
  /\ ~paused[r]
  /\ link[r] = "open"
  /\ role[r] = "standby"
  /\ Leaders = {}
  /\ role' = [role EXCEPT ![r] = "leader"]
  /\ UNCHANGED <<phase, up, link, crashed, deposed, verdict>>
  /\ UNCHANGED Frozen

DeposedStop(r) ==
  /\ phase = "checking"
  /\ up[r]
  /\ ~paused[r]
  /\ link[r] = "cut" \/ r \in stalled
  /\ role[r] # "leader"
  /\ up' = [up EXCEPT ![r] = FALSE]
  /\ role' = [role EXCEPT ![r] = "none"]
  /\ deposed' = deposed \cup {r}
  /\ crashed' = (crashed \/ r \notin starved)
  /\ UNCHANGED <<phase, link, verdict>>
  /\ UNCHANGED Frozen

Crash(r) ==
  /\ phase = "checking"
  /\ up[r]
  /\ link[r] = "open"
  /\ ~paused[r]
  /\ ~crashed
  /\ up' = [up EXCEPT ![r] = FALSE]
  /\ role' = [role EXCEPT ![r] = "none"]
  /\ crashed' = TRUE
  /\ UNCHANGED <<phase, link, deposed, verdict>>
  /\ UNCHANGED Frozen

EndCheck(v) ==
  /\ phase = "checking"
  /\ phase' = "ending"
  /\ verdict' = v
  /\ UNCHANGED <<up, link, role, crashed, deposed>>
  /\ UNCHANGED Frozen

Stop(r) ==
  /\ phase = "ending"
  /\ up[r]
  /\ up' = [up EXCEPT ![r] = FALSE]
  /\ role' = [role EXCEPT ![r] = "none"]
  /\ paused' = [paused EXCEPT ![r] = FALSE]
  /\ UNCHANGED <<phase, link, crashed, deposed, verdict, stalled, starved>>

Finish ==
  /\ phase = "ending"
  /\ \A r \in R : ~up[r]
  /\ phase' = "done"
  /\ verdict' = IF crashed THEN "fail" ELSE IF verdict = "none" THEN "pass" ELSE verdict
  /\ UNCHANGED <<up, link, role, crashed, deposed>>
  /\ UNCHANGED Frozen

Step ==
  \/ \E r \in R : Start(r) \/ DieDuringStart(r) \/ Elect(r) \/ Cut(r) \/ Pause(r) \/ Resume(r) \/ TakeLead(r) \/ DeposedStop(r) \/ Crash(r) \/ Stop(r)
  \/ BeginCheck
  \/ \E v \in {"pass", "fail"} : EndCheck(v)
  \/ Finish

OneLeaderStep == Cardinality({r \in R : role'[r] = "leader"}) <= 1
LeaderSeesTheStoreStep == \A r \in R : role'[r] = "leader" => link'[r] = "open"
PartitionDropsTheLeadStep ==
  \A r \in R : (link[r] = "open" /\ link'[r] = "cut" /\ role[r] = "leader") => role'[r] # "leader"
PausedNeverLeadsStep == \A r \in R : paused'[r] => role'[r] # "leader"
CheckOnlyOnAWholePairStep ==
  (phase # "checking" /\ phase' = "checking") =>
    /\ \A r \in R : up'[r]
    /\ Cardinality({r \in R : role'[r] = "leader"}) = 1
StartDeathIsCouldNotStartStep ==
  (phase = "starting" /\ phase' = "ending") => verdict' = "couldNotStart" /\ ~crashed'
DeposedStopIsPlannedStep ==
  (\E r \in R : r \notin deposed /\ r \in deposed') => crashed' = crashed

Slips ==
  (IF OneLeaderStep THEN {} ELSE {"OneLeader"})
  \cup (IF LeaderSeesTheStoreStep THEN {} ELSE {"LeaderSeesTheStore"})
  \cup (IF PartitionDropsTheLeadStep THEN {} ELSE {"PartitionDropsTheLead"})
  \cup (IF CheckOnlyOnAWholePairStep THEN {} ELSE {"CheckOnlyOnAWholePair"})
  \cup (IF StartDeathIsCouldNotStartStep THEN {} ELSE {"StartDeathIsCouldNotStart"})
  \cup (IF DeposedStopIsPlannedStep THEN {} ELSE {"DeposedStopIsPlanned"})
  \cup (IF PausedNeverLeadsStep THEN {} ELSE {"PausedNeverLeads"})

Next == Step /\ slipped' = slipped \cup Slips

Spec == Init /\ [][Next]_<<vars, slipped>>
  /\ \A r \in R : WF_vars(Start(r)) /\ WF_vars(Stop(r)) /\ WF_vars(Resume(r))
  /\ WF_vars(\E q \in R : Elect(q))
  /\ WF_vars(BeginCheck)
  /\ WF_vars(\E v \in {"pass", "fail"} : EndCheck(v))
  /\ WF_vars(Finish)

OneLeader == "OneLeader" \notin slipped
LeaderSeesTheStore == "LeaderSeesTheStore" \notin slipped
PartitionDropsTheLead == "PartitionDropsTheLead" \notin slipped
CheckOnlyOnAWholePair == "CheckOnlyOnAWholePair" \notin slipped
StartDeathIsCouldNotStart == "StartDeathIsCouldNotStart" \notin slipped
DeposedStopIsPlanned == "DeposedStopIsPlanned" \notin slipped
PausedNeverLeads == "PausedNeverLeads" \notin slipped
NothingLeftPaused == phase = "done" => \A r \in R : ~paused[r]
UnplannedCrashFails == (phase = "done" /\ crashed) => verdict = "fail"
CouldNotStartIsNotACrash == verdict = "couldNotStart" => ~crashed /\ phase \in {"ending", "done"}
NoDeadEnd == phase # "done" => ENABLED Step
AlwaysEnds == <>(phase = "done")
====
