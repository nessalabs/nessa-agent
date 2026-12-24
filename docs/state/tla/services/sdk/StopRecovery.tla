---------------- MODULE StopRecovery ----------------
EXTENDS Naturals, FiniteSets
\* Finite safety abstraction; stuttering and incomplete operations are allowed.
VARIABLES phase, cause, saved, edge, declined, successors, restarts
vars == <<phase, cause, saved, edge, declined, successors, restarts>>
Causes == {"Person", "Session", "Interrupted", "RetryableFailure", "FinalFailure", "Finished"}
Stops == {"Person", "Session"}
\* What a restart reads. A run that ended before anything of it was saved reads as cut off.
Read == IF cause \notin Stops /\ saved = "Nothing" THEN "Interrupted" ELSE cause
Owed == Read \in {"Interrupted", "RetryableFailure"}
Init == phase = "Unfinished" /\ cause \in Causes /\ saved \in {"Nothing", "Outcome", "Result"} /\ edge = FALSE /\ declined = FALSE /\ successors = 0 /\ restarts = 0
Restart == restarts < 2 /\ restarts' = restarts + 1 /\ UNCHANGED <<phase, cause, saved, edge, declined, successors>>
SaveFinishedResult == phase = "Unfinished" /\ Read = "Finished" /\ saved = "Outcome" /\ saved' = "Result" /\ UNCHANGED <<phase, cause, edge, declined, successors, restarts>>
SaveSourceEdge == phase = "Unfinished" /\ (Read = "Finished" => saved = "Result") /\ phase' = "Settled" /\ edge' = TRUE /\ UNCHANGED <<cause, saved, declined, successors, restarts>>
FinishWithoutSuccessor == phase = "Settled" /\ ~Owed /\ phase' = "Done" /\ UNCHANGED <<cause, saved, edge, declined, successors, restarts>>
DeclineOwed == phase = "Settled" /\ Owed /\ successors = 0 /\ declined' = TRUE /\ UNCHANGED <<phase, cause, saved, edge, successors, restarts>>
AdmitSuccessor == phase = "Settled" /\ Owed /\ ~declined /\ edge /\ phase' = "Continued" /\ successors' = 1 /\ UNCHANGED <<cause, saved, edge, declined, restarts>>
Next == Restart \/ SaveFinishedResult \/ SaveSourceEdge \/ FinishWithoutSuccessor \/ DeclineOwed \/ AdmitSuccessor
Spec == Init /\ [][Next]_vars
TypeOK == phase \in {"Unfinished", "Settled", "Done", "Continued"} /\ cause \in Causes /\ saved \in {"Nothing", "Outcome", "Result"} /\ edge \in BOOLEAN /\ declined \in BOOLEAN /\ successors \in 0..1 /\ restarts \in 0..2
CapturedStopNeverContinued == cause \in Stops => successors = 0
FinishedTurnNeverRunsAgain == cause = "Finished" /\ saved # "Nothing" => successors = 0
NoTurnIsLeftWithoutAnEnding == phase = "Unfinished" => ENABLED (SaveFinishedResult \/ SaveSourceEdge)
DeclineWinsBeforeAdmission == declined => successors = 0
SuccessorNeedsSourceEdge == successors = 1 => edge
FinalStopKeepsCause == cause \in Stops => ~declined
=============================================================================
