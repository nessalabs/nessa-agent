---- MODULE EvalWorld ----
EXTENDS Naturals, FiniteSets
CONSTANTS R, MaxKills, Escapers, Seen

NeedsDef == [x \in R |-> CASE x = "g" -> {"p"} [] x = "a" -> {"g"} [] x = "w" -> {"g"} [] OTHER -> {}]

VARIABLES res, phase, kills, verdict, escaped, outside, crashed, pendingKill, reallyCrashed, slipped

vars == <<res, phase, kills, verdict, escaped, outside, crashed, pendingKill, reallyCrashed>>

Dependents(r) == {x \in R : r \in NeedsDef[x]}
Live(r) == res[r] \in {"up", "dead", "hung"}
Sees(r) == r \in Seen
Visible == {r \in outside : Sees(r)}

TypeOK ==
  /\ res \in [R -> {"none", "up", "dead", "hung", "stopped"}]
  /\ phase \in {"starting", "checking", "ending", "done"}
  /\ verdict \in {"none", "pass", "fail"}
  /\ escaped \subseteq R
  /\ outside \subseteq R
  /\ crashed \in BOOLEAN
  /\ pendingKill \subseteq R
  /\ reallyCrashed \in BOOLEAN

Init ==
  /\ res = [r \in R |-> "none"]
  /\ phase = "starting"
  /\ kills = 0
  /\ verdict = "none"
  /\ escaped = {}
  /\ outside = {}
  /\ crashed = FALSE
  /\ pendingKill = {}
  /\ reallyCrashed = FALSE
  /\ slipped = {}

Start(r) ==
  /\ phase = "starting"
  /\ res[r] = "none"
  /\ \A d \in NeedsDef[r] : res[d] = "up"
  /\ res' = [res EXCEPT ![r] = "up"]
  /\ UNCHANGED <<phase, kills, verdict, escaped, outside, crashed, pendingKill, reallyCrashed>>

StartFails(r) ==
  /\ phase = "starting"
  /\ res[r] = "none"
  /\ \A d \in NeedsDef[r] : res[d] = "up"
  /\ phase' = "ending"
  /\ verdict' = "fail"
  /\ UNCHANGED <<res, kills, escaped, outside, crashed, pendingKill, reallyCrashed>>

DiedDuringStart ==
  /\ phase = "starting"
  /\ \E r \in R : res[r] = "dead"
  /\ phase' = "ending"
  /\ verdict' = "fail"
  /\ UNCHANGED <<res, kills, escaped, outside, crashed, pendingKill, reallyCrashed>>

BeginCheck ==
  /\ phase = "starting"
  /\ \A r \in R : res[r] = "up"
  /\ phase' = "checking"
  /\ UNCHANGED <<res, kills, verdict, escaped, outside, crashed, pendingKill, reallyCrashed>>

RequestKill(r) ==
  /\ phase \in {"starting", "checking", "ending"}
  /\ res[r] = "up"
  /\ r \notin pendingKill
  /\ kills < MaxKills
  /\ pendingKill' = pendingKill \cup {r}
  /\ kills' = kills + 1
  /\ UNCHANGED <<res, phase, verdict, escaped, outside, crashed, reallyCrashed>>

Exit(r, cause) ==
  /\ phase \in {"starting", "checking", "ending"}
  /\ res[r] = "up"
  /\ cause = "killed" => r \in pendingKill
  /\ cause = "crashed" => ~reallyCrashed
  /\ res' = [res EXCEPT ![r] = "dead"]
  /\ pendingKill' = pendingKill \ {r}
  /\ reallyCrashed' = (reallyCrashed \/ cause = "crashed")
  /\ crashed' = (crashed \/ cause = "crashed")
  /\ UNCHANGED <<phase, kills, verdict, escaped, outside>>

EscapeOutside(r) ==
  /\ r \in Escapers
  /\ res[r] = "up"
  /\ r \notin outside
  /\ outside' = outside \cup {r}
  /\ UNCHANGED <<res, phase, kills, verdict, escaped, crashed, pendingKill, reallyCrashed>>

Escape(r) ==
  /\ r \in Escapers
  /\ res[r] = "up"
  /\ r \notin escaped
  /\ escaped' = escaped \cup {r}
  /\ UNCHANGED <<res, phase, kills, verdict, outside, crashed, pendingKill, reallyCrashed>>

Restart(r) ==
  /\ phase = "checking"
  /\ res[r] = "dead"
  /\ \A d \in NeedsDef[r] : res[d] = "up"
  /\ res' = [res EXCEPT ![r] = "up"]
  /\ UNCHANGED <<phase, kills, verdict, escaped, outside, crashed, pendingKill, reallyCrashed>>

EndCheck(v) ==
  /\ phase = "checking"
  /\ phase' = "ending"
  /\ verdict' = v
  /\ UNCHANGED <<res, kills, escaped, outside, crashed, pendingKill, reallyCrashed>>

StopHangs(r) ==
  /\ phase = "ending"
  /\ res[r] = "up"
  /\ \A x \in Dependents(r) : ~Live(x)
  /\ res' = [res EXCEPT ![r] = "hung"]
  /\ UNCHANGED <<phase, kills, verdict, escaped, outside, crashed, pendingKill, reallyCrashed>>

Stop(r) ==
  /\ phase = "ending"
  /\ Live(r)
  /\ \A x \in Dependents(r) : ~Live(x)
  /\ res' = [res EXCEPT ![r] = "stopped"]
  /\ escaped' = escaped \ {r}
  /\ pendingKill' = pendingKill \ {r}
  /\ UNCHANGED <<phase, kills, verdict, outside, crashed, reallyCrashed>>

Sweep ==
  /\ phase = "ending"
  /\ \A r \in R : ~Live(r)
  /\ Visible # {}
  /\ outside' = outside \ Visible
  /\ verdict' = "fail"
  /\ UNCHANGED <<res, phase, kills, escaped, crashed, pendingKill, reallyCrashed>>

Finish ==
  /\ phase = "ending"
  /\ \A r \in R : ~Live(r)
  /\ Visible = {}
  /\ phase' = "done"
  /\ verdict' = IF crashed THEN "fail" ELSE verdict
  /\ UNCHANGED <<res, kills, escaped, outside, crashed, pendingKill, reallyCrashed>>

Step ==
  \/ \E r \in R : Start(r) \/ StartFails(r) \/ RequestKill(r) \/ (\E c \in {"killed", "crashed"} : Exit(r, c)) \/ Escape(r) \/ EscapeOutside(r) \/ Restart(r) \/ StopHangs(r) \/ Stop(r)
  \/ BeginCheck
  \/ DiedDuringStart
  \/ \E v \in {"pass", "fail"} : EndCheck(v)
  \/ Sweep
  \/ Finish

StopsDependentsFirstStep == \A r \in R : (Live(r) /\ res'[r] = "stopped") => \A x \in Dependents(r) : ~Live(x)
CheckOnlyOnAWholeWorldStep == (phase # "checking" /\ phase' = "checking") => \A r \in R : res[r] = "up"
LeakFailsStep == (outside' \subseteq outside /\ outside' # outside) => verdict' = "fail"

Slips ==
  (IF StopsDependentsFirstStep THEN {} ELSE {"StopsDependentsFirst"})
  \cup (IF CheckOnlyOnAWholeWorldStep THEN {} ELSE {"CheckOnlyOnAWholeWorld"})
  \cup (IF LeakFailsStep THEN {} ELSE {"LeakFails"})

Next == Step /\ slipped' = slipped \cup Slips

Spec == Init /\ [][Next]_<<vars, slipped>>
  /\ \A r \in R : WF_vars(Stop(r))
  /\ WF_vars(Sweep) /\ WF_vars(Finish) /\ WF_vars(BeginCheck) /\ WF_vars(DiedDuringStart)
  /\ WF_vars(\E q \in R : Start(q)) /\ WF_vars(\E v \in {"pass", "fail"} : EndCheck(v))

StopsDependentsFirst == "StopsDependentsFirst" \notin slipped
CheckOnlyOnAWholeWorld == "CheckOnlyOnAWholeWorld" \notin slipped
LeakFails == "LeakFails" \notin slipped
NothingLeftRunning == phase = "done" => (\A r \in R : res[r] \in {"none", "stopped"}) /\ escaped = {} /\ outside = {}
CrashFails == (phase = "done" /\ reallyCrashed) => verdict = "fail"
StartFailureFails == (phase = "done" /\ (\E r \in R : res[r] = "none")) => verdict = "fail"
NoDeadEnd == phase # "done" => ENABLED Step
AlwaysEnds == <>(phase = "done")
====
