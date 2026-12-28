---------------- MODULE TurnStop ----------------
EXTENDS Naturals
\* One turn on its way from the queue to its end, and two calls that stop it.
\* `place` is where the turn is: it waits, it was selected and is prepared, the
\* agent has it, its outcome is known and is being saved, or it ended. The lifecycle
\* keeps `mark`, the first stop that reached the turn, and `asks`, the calls that
\* asked the agent and were not refused. The session may still owe a turn that ended
\* "Closed" or "Failed". `given` never goes back: the agent got the words. `can` is
\* whether the agent can stop one turn. A call looks at the lifecycle, tries the
\* queue, and looks again.
VARIABLES can, place, how, mark, asks, given, step, answer
vars == <<can, place, how, mark, asks, given, step, answer>>
Calls == {"A", "B"}
Init ==
  /\ can \in BOOLEAN /\ place = "Queued" /\ how = "None" /\ mark = "None"
  /\ asks = {} /\ given = FALSE
  /\ step = [c \in Calls |-> "Idle"] /\ answer = [c \in Calls |-> "None"]

End(word) == place' = "Ended" /\ how' = word
Settle(word) == place' = "Settling" /\ how' = word

\* Taking a turn from the queue and making it findable by its id are one step.
Select ==
  /\ place = "Queued" /\ mark = "None" /\ place' = "Selected"
  /\ UNCHANGED <<how, mark, asks, given, step, answer>>
HandOver ==
  /\ place = "Selected" /\ mark = "None" /\ place' = "Running" /\ given' = TRUE
  /\ UNCHANGED <<how, mark, asks, step, answer>>
FailBefore ==
  /\ place = "Selected" /\ mark # "Close"
  /\ Settle(IF mark = "Stop" THEN "Stopped" ELSE "Failed")
  /\ UNCHANGED <<mark, asks, given, step, answer>>
SeeTheStop ==
  /\ place = "Selected" /\ mark = "Stop" /\ End("Stopped")
  /\ UNCHANGED <<mark, asks, given, step, answer>>
\* Also when a hook or a save then fails: a known outcome stays.
Finish ==
  /\ place = "Running" /\ Settle("Itself")
  /\ UNCHANGED <<mark, asks, given, step, answer>>
AgentStops ==
  /\ place = "Running" /\ asks # {} /\ Settle("Stopped")
  /\ UNCHANGED <<mark, asks, given, step, answer>>
AgentDies ==
  /\ place = "Running" /\ Settle(IF asks # {} \/ mark = "Stop" THEN "Stopped" ELSE "Failed")
  /\ UNCHANGED <<mark, asks, given, step, answer>>
Settled ==
  /\ place = "Settling" /\ place' = "Ended"
  /\ UNCHANGED <<how, mark, asks, given, step, answer>>
Close ==
  /\ place \in {"Queued", "Selected", "Running"} /\ mark = "None"
  /\ mark' = IF asks # {} THEN "Stop" ELSE "Close"
  /\ UNCHANGED <<place, how, asks, given, step, answer>>
CloseEnds ==
  /\ \/ place \in {"Queued", "Selected"} /\ mark = "Close"
     \/ place = "Running" /\ mark # "None"
  /\ End(IF mark = "Stop" THEN "Stopped" ELSE "Closed")
  /\ UNCHANGED <<mark, asks, given, step, answer>>

Go(c, to) == step' = [step EXCEPT ![c] = to] /\ UNCHANGED answer
Answer(c, word) ==
  step' = [step EXCEPT ![c] = "Done"] /\ answer' = [answer EXCEPT ![c] = word]
\* The calls are alike, so "A" is the one that starts first.
Stop(c) ==
  /\ step[c] = "Idle" /\ (c = "B" => step["A"] # "Idle") /\ Go(c, "Look")
  /\ UNCHANGED <<place, how, mark, asks, given>>
Look(c) ==
  /\ step[c] \in {"Look", "LookAgain"}
  /\ CASE place \in {"Queued", "Settling", "Ended"} ->
            /\ IF step[c] = "Look" THEN Go(c, "Queue") ELSE Answer(c, "Ended")
            /\ UNCHANGED <<mark, asks>>
       [] place \in {"Selected", "Running"} /\ mark = "Close" ->
            Answer(c, "Closed") /\ UNCHANGED <<mark, asks>>
       [] place = "Selected" /\ mark # "Close" ->
            mark' = "Stop" /\ Answer(c, "Ok") /\ UNCHANGED asks
       [] place = "Running" /\ mark = "Stop" ->
            Answer(c, "Ok") /\ UNCHANGED <<mark, asks>>
       [] place = "Running" /\ mark = "None" /\ ~can ->
            Answer(c, "Unsupported") /\ UNCHANGED <<mark, asks>>
       [] place = "Running" /\ mark = "None" /\ can ->
            asks' = asks \cup {c} /\ Go(c, "Asking") /\ UNCHANGED mark
  /\ UNCHANGED <<place, how, given>>
TryTheQueue(c) ==
  /\ step[c] = "Queue"
  /\ IF place = "Queued"
     THEN End("Stopped") /\ Answer(c, "Ok")
     ELSE Go(c, "LookAgain") /\ UNCHANGED <<place, how>>
  /\ UNCHANGED <<mark, asks, given>>
\* An answer that got lost leaves the turn asked. A refusal takes only its own back.
AgentAnswers(c) ==
  /\ step[c] = "Asking" /\ \E word \in {"Ok", "Undelivered"} : Answer(c, word)
  /\ UNCHANGED <<place, how, mark, asks, given>>
AgentRefuses(c) ==
  /\ step[c] = "Asking" /\ asks' = asks \ {c} /\ Answer(c, "Refused")
  /\ UNCHANGED <<place, how, mark, given>>

Next ==
  \/ Select \/ HandOver \/ FailBefore \/ SeeTheStop \/ Finish \/ AgentStops
  \/ AgentDies \/ Settled \/ Close \/ CloseEnds
  \/ \E c \in Calls : \/ Stop(c) \/ Look(c) \/ TryTheQueue(c)
                      \/ AgentAnswers(c) \/ AgentRefuses(c)
Spec == Init /\ [][Next /\ UNCHANGED can]_vars

TypeOK ==
  /\ can \in BOOLEAN /\ asks \subseteq Calls /\ given \in BOOLEAN
  /\ mark \in {"None", "Stop", "Close"}
  /\ place \in {"Queued", "Selected", "Running", "Settling", "Ended"}
  /\ how \in {"None", "Itself", "Failed", "Stopped", "Closed"}
  /\ step \in [Calls -> {"Idle", "Look", "Queue", "LookAgain", "Asking", "Done"}]
  /\ answer \in [Calls -> {"None", "Ok", "Ended", "Closed", "Unsupported",
                           "Undelivered", "Refused"}]
Over == place \in {"Settling", "Ended"}
Ok == \E c \in Calls : answer[c] = "Ok"
OkReachesTheTurn == Ok => Over \/ mark = "Stop" \/ asks # {}
OkIsNeverOwed ==
  Ok => how \notin {"Closed", "Failed"} /\ (mark # "Close" \/ how = "Stopped")
EndedMeansEnded == \A c \in Calls : answer[c] = "Ended" => Over
Asked(c) == step[c] = "Asking" \/ answer[c] \in {"Refused", "Undelivered"} \/ c \in asks
StoppedBeforeMeansNeverGiven == (Ok /\ \A c \in Calls : ~Asked(c)) => ~given
\* A close that came before the refusal has already ended the turn as stopped.
RefusedTouchesNothing ==
  \A c \in Calls :
    /\ answer[c] \in {"Closed", "Unsupported", "Refused"} => c \notin asks
    /\ (answer[c] \in {"Closed", "Unsupported"} /\ \A d \in Calls \ {c} : step[d] = "Idle")
         => mark # "Stop" /\ how # "Stopped"
ClosedMeansClosing == \A c \in Calls : answer[c] = "Closed" => mark = "Close"
OnlyAStopStops == how = "Stopped" => \E c \in Calls : step[c] # "Idle"
=============================================================================
