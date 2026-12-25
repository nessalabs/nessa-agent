---------------- MODULE AgentHandles ----------------
EXTENDS Naturals
\* A started agent as its embedding program sees it: two turns, the two ways to
\* close, the agent program dying, and a cleanup whose release or record fails.
\* `kept` is what had been admitted when a waiting close began. Starting and
\* letting the last handle go are in AgentStartAndDrop. A turn that finished,
\* failed or was stopped by its own stop is Ended; one a close cut names the close.
VARIABLES life, why, proc, saved, turn, kept, idle, cut
vars == <<life, why, proc, saved, turn, kept, idle, cut>>
T == 1..2
Live == {"Saving", "Queued", "Running", "Review"}
Cuts == {"Now", "Restart"}
Unsettled == {t \in T : turn[t] \in Live}
Admitted == {t \in T : turn[t] # "None"}
Active == {t \in T : turn[t] \in {"Running", "Review"}}
Working == life \in {"Open", "Draining"}
Init ==
  /\ life = "Open" /\ why = "None" /\ proc = "Up"
  /\ saved = "Pending" /\ turn = [t \in T |-> "None"] /\ kept = {}
  /\ idle = "No" /\ cut = "No"

MaySend == life = "Open"
Send(t) ==
  /\ MaySend /\ turn[t] = "None" /\ (t = 2 => turn[1] # "None")
  /\ turn' = [turn EXCEPT ![t] = "Saving"]
  /\ UNCHANGED <<life, why, proc, saved, kept, idle, cut>>
Admit(t) ==
  /\ Working /\ turn[t] = "Saving" /\ turn' = [turn EXCEPT ![t] = "Queued"]
  /\ UNCHANGED <<life, why, proc, saved, kept, idle, cut>>
Dispatch(t) ==
  /\ Working /\ proc = "Up" /\ turn[t] = "Queued" /\ Active = {}
  /\ turn' = [turn EXCEPT ![t] = "Running"]
  /\ UNCHANGED <<life, why, proc, saved, kept, idle, cut>>
AskReview(t) ==
  /\ Working /\ turn[t] = "Running" /\ turn' = [turn EXCEPT ![t] = "Review"]
  /\ UNCHANGED <<life, why, proc, saved, kept, idle, cut>>
MayAnswer == Working
Answer(t) ==
  /\ MayAnswer /\ turn[t] = "Review" /\ turn' = [turn EXCEPT ![t] = "Running"]
  /\ UNCHANGED <<life, why, proc, saved, kept, idle, cut>>
Finish(t) ==
  /\ Working /\ turn[t] = "Running" /\ turn' = [turn EXCEPT ![t] = "Ended"]
  /\ UNCHANGED <<life, why, proc, saved, kept, idle, cut>>
StopTurn(t) ==
  /\ Working /\ turn[t] \in Live /\ turn' = [turn EXCEPT ![t] = "Ended"]
  /\ UNCHANGED <<life, why, proc, saved, kept, idle, cut>>

ProgramDies ==
  /\ Working /\ proc = "Up" /\ proc' = "Broken"
  /\ turn' = [t \in T |-> IF turn[t] \in {"Queued", "Running", "Review"} THEN "Ended" ELSE turn[t]]
  /\ UNCHANGED <<life, why, saved, kept, idle, cut>>
Recover ==
  /\ Working /\ proc = "Broken" /\ Unsettled # {} /\ proc' = "Up"
  /\ UNCHANGED <<life, why, saved, turn, kept, idle, cut>>
RecoverFails ==
  /\ Working /\ proc = "Broken" /\ Unsettled # {}
  /\ turn' = [t \in T |-> IF t \in Unsettled THEN "Ended" ELSE turn[t]]
  /\ why' = "Trouble"
  /\ life' = IF life = "Draining" THEN "Closing" ELSE "Stuck"
  /\ UNCHANGED <<proc, saved, kept, idle, cut>>

CloseWhenIdle ==
  /\ idle = "No"
  /\ IF life = "Closed"
       THEN idle' = "Released" /\ UNCHANGED <<life, kept, saved, why>>
       ELSE /\ idle' = "Waiting"
            /\ life' = CASE life = "Open" -> "Draining" [] life = "Stuck" -> "Closing" [] OTHER -> life
            /\ kept' = IF life = "Open" THEN Admitted ELSE kept
            /\ saved' = IF life = "Stuck" THEN "Pending" ELSE saved
            /\ UNCHANGED why
  /\ UNCHANGED <<proc, turn, cut>>
CloseCut(k) ==
  /\ cut = "No"
  /\ IF life = "Closed"
       THEN cut' = "Released" /\ UNCHANGED <<life, saved, why, turn>>
       ELSE /\ cut' = "Waiting" /\ life' = "Closing"
            /\ saved' = IF life = "Stuck" THEN "Pending" ELSE saved
            /\ why' = IF why = "None" THEN k ELSE why
            /\ turn' = [t \in T |-> IF t \in Unsettled THEN why' ELSE turn[t]]
  /\ UNCHANGED <<proc, kept, idle>>
Drained ==
  /\ life = "Draining" /\ Unsettled = {} /\ life' = "Closing" /\ why' = "Idle"
  /\ UNCHANGED <<proc, saved, turn, kept, idle, cut>>
Told(call, word) == IF call = "Waiting" THEN word ELSE call
Release ==
  /\ life = "Closing" /\ proc # "Down" /\ proc' = "Down"
  /\ UNCHANGED <<life, why, saved, turn, kept, idle, cut>>
Record ==
  /\ life = "Closing" /\ saved = "Pending" /\ saved' = "Yes"
  /\ UNCHANGED <<life, why, proc, turn, kept, idle, cut>>
CleanupFails ==
  /\ life = "Closing" /\ (proc # "Down" \/ saved = "Pending")
  /\ life' = "Stuck"
  /\ idle' = Told(idle, "Kept") /\ cut' = Told(cut, "Kept")
  /\ UNCHANGED <<why, proc, saved, turn, kept>>
Closes ==
  /\ life = "Closing" /\ proc = "Down" /\ saved = "Yes" /\ life' = "Closed"
  /\ idle' = Told(idle, "Released") /\ cut' = Told(cut, "Released")
  /\ UNCHANGED <<why, proc, saved, turn, kept>>

Cleanup == Release \/ Record \/ CleanupFails \/ Closes
Next ==
  \/ ProgramDies \/ Recover \/ RecoverFails
  \/ CloseWhenIdle \/ (\E k \in Cuts : CloseCut(k)) \/ Drained \/ Cleanup
  \/ \E t \in T : Send(t) \/ Admit(t) \/ Dispatch(t) \/ AskReview(t) \/ Answer(t) \/ Finish(t) \/ StopTurn(t)
\* The agent program ends its turns, and somebody answers its reviews.
Fairness ==
  /\ WF_vars(Cleanup) /\ WF_vars(Drained)
  /\ WF_vars(Recover \/ RecoverFails)
  /\ \A t \in T : WF_vars(Admit(t)) /\ SF_vars(Dispatch(t)) /\ SF_vars(Finish(t)) /\ WF_vars(Answer(t))
Spec == Init /\ [][Next]_vars /\ Fairness

TypeOK ==
  /\ life \in {"Open", "Draining", "Closing", "Stuck", "Closed"}
  /\ proc \in {"Up", "Broken", "Down"}
  /\ why \in {"None", "Idle", "Trouble"} \cup Cuts
  /\ saved \in {"Pending", "Yes"} /\ kept \subseteq T
  /\ turn \in [T -> {"None", "Ended", "Idle", "Trouble"} \cup Live \cup Cuts]
  /\ idle \in {"No", "Waiting", "Released", "Kept"} /\ cut \in {"No", "Waiting", "Released", "Kept"}
ClosedHoldsNoWork == life \in {"Closing", "Stuck", "Closed"} => Unsettled = {}
DrainingTakesNothingNew == life = "Draining" => Admitted \subseteq kept
OnlyAnAskedCloseCuts == \A t \in T : turn[t] \in {"Idle", "Trouble"} \cup Cuts => cut # "No" /\ turn[t] \in Cuts
FirstCauseStays == \A t \in T : turn[t] \in Cuts => turn[t] = why
ReleasedIsTrue == "Released" \in {idle, cut} => proc = "Down" /\ saved = "Yes" /\ life = "Closed"
CloseCanFinish ==
  /\ "Waiting" \in {idle, cut} => life \in {"Draining", "Closing"}
  /\ life = "Draining" => \A t \in T : turn[t] = "Review" => ENABLED Answer(t)
IdleCloseAnswers == (idle = "Waiting") ~> (idle # "Waiting")
CutCloseAnswers == (cut = "Waiting") ~> (cut # "Waiting")
=============================================================================
