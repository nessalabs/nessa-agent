---------------- MODULE TurnStop ----------------
EXTENDS Naturals
\* One turn on its way from the queue to its end, and one call that stops it. The
\* call asks three owners in turn, and the turn may move between two of them.
\* `place` is where the turn is: it waits, it was selected and is prepared, the
\* agent has it, or it ended. `marked` is the lifecycle's stop on a selected turn.
\* `asked` is whether the agent was asked to stop it. `given` never goes back: the
\* agent got the words. `can` is whether the agent can stop one turn.
VARIABLES can, place, how, marked, asked, given, step, answer
vars == <<can, place, how, marked, asked, given, step, answer>>
Init ==
  /\ can \in BOOLEAN /\ place = "Queued" /\ how = "None"
  /\ marked = FALSE /\ asked = FALSE /\ given = FALSE
  /\ step = "Idle" /\ answer = "None"

End(word) == place' = "Ended" /\ how' = word

\* Taking a turn from the queue and making it findable by its id are one step.
Select ==
  /\ place = "Queued" /\ place' = "Selected"
  /\ UNCHANGED <<how, marked, asked, given, step, answer>>
HandOver ==
  /\ place = "Selected" /\ ~marked /\ place' = "Running" /\ given' = TRUE
  /\ UNCHANGED <<how, marked, asked, step, answer>>
SeeTheMark ==
  /\ place = "Selected" /\ marked /\ End("Stopped")
  /\ UNCHANGED <<marked, asked, given, step, answer>>
Finish ==
  /\ place = "Running" /\ End("Itself")
  /\ UNCHANGED <<marked, asked, given, step, answer>>
AgentStops ==
  /\ place = "Running" /\ asked /\ End("Stopped")
  /\ UNCHANGED <<marked, asked, given, step, answer>>
Closed ==
  /\ place # "Ended" /\ End("Closed")
  /\ UNCHANGED <<marked, asked, given, step, answer>>

Stop ==
  /\ step = "Idle" /\ step' = "Queue"
  /\ UNCHANGED <<place, how, marked, asked, given, answer>>
AskTheQueue ==
  /\ step = "Queue"
  /\ IF place = "Queued"
     THEN End("Stopped") /\ step' = "Done" /\ answer' = "Ok"
     ELSE step' = "Lifecycle" /\ UNCHANGED <<place, how, answer>>
  /\ UNCHANGED <<marked, asked, given>>
AskTheLifecycle ==
  /\ step = "Lifecycle"
  /\ IF place = "Selected"
     THEN marked' = TRUE /\ step' = "Done" /\ answer' = "Ok"
     ELSE step' = "Agent" /\ UNCHANGED <<marked, answer>>
  /\ UNCHANGED <<place, how, asked, given>>
AskTheAgent ==
  /\ step = "Agent" /\ step' = "Done"
  /\ IF place = "Running"
     THEN /\ answer' = IF can THEN "Ok" ELSE "Unsupported"
          /\ asked' = can
     ELSE answer' = "NotRunning" /\ UNCHANGED asked
  /\ UNCHANGED <<place, how, marked, given>>

Next ==
  \/ Select \/ HandOver \/ SeeTheMark \/ Finish \/ AgentStops \/ Closed
  \/ Stop \/ AskTheQueue \/ AskTheLifecycle \/ AskTheAgent
Spec == Init /\ [][Next /\ UNCHANGED can]_vars

TypeOK ==
  /\ can \in BOOLEAN /\ marked \in BOOLEAN /\ asked \in BOOLEAN /\ given \in BOOLEAN
  /\ place \in {"Queued", "Selected", "Running", "Ended"}
  /\ how \in {"None", "Itself", "Stopped", "Closed"}
  /\ step \in {"Idle", "Queue", "Lifecycle", "Agent", "Done"}
  /\ answer \in {"None", "Ok", "NotRunning", "Unsupported"}
OkReachesTheTurn ==
  answer = "Ok" => \/ place = "Ended"
                   \/ place = "Selected" /\ marked
                   \/ place = "Running" /\ asked
NotRunningMeansEnded == answer = "NotRunning" => place = "Ended"
StoppedBeforeMeansNeverGiven == answer = "Ok" /\ ~asked => ~given
UnsupportedTouchesNothing ==
  answer = "Unsupported" => given /\ ~marked /\ ~asked /\ how # "Stopped"
OnlyAStopStops == how = "Stopped" => step # "Idle"
=============================================================================
