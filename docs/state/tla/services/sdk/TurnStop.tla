---------------- MODULE TurnStop ----------------
EXTENDS Naturals
\* One turn on its way from the queue to its end, and one call that stops it.
\* `place` is where the turn is: it waits, it was selected and is prepared, the
\* agent has it, the agent is done with it and the engine settles it, or it ended.
\* The lifecycle keeps `mark`, the first stop that reached the turn, and `asked`,
\* that this call asked the agent. A "Closed" turn is one the session may still owe.
\* `given` never goes back: the agent got the words. `can` is whether the agent can
\* stop one turn. The call looks at the lifecycle, tries the queue, and looks again.
VARIABLES can, place, how, mark, asked, given, step, answer
vars == <<can, place, how, mark, asked, given, step, answer>>
Init ==
  /\ can \in BOOLEAN /\ place = "Queued" /\ how = "None" /\ mark = "None"
  /\ asked = FALSE /\ given = FALSE /\ step = "Idle" /\ answer = "None"

End(word) == place' = "Ended" /\ how' = word
Settle(word) == place' = "Settling" /\ how' = word

\* Taking a turn from the queue and making it findable by its id are one step.
Select ==
  /\ place = "Queued" /\ mark = "None" /\ place' = "Selected"
  /\ UNCHANGED <<how, mark, asked, given, step, answer>>
HandOver ==
  /\ place = "Selected" /\ mark = "None" /\ place' = "Running" /\ given' = TRUE
  /\ UNCHANGED <<how, mark, asked, step, answer>>
FailBefore ==
  /\ place = "Selected" /\ End("Failed")
  /\ UNCHANGED <<mark, asked, given, step, answer>>
SeeTheStop ==
  /\ place = "Selected" /\ mark = "Stop" /\ End("Stopped")
  /\ UNCHANGED <<mark, asked, given, step, answer>>
Finish ==
  /\ place = "Running" /\ Settle("Itself")
  /\ UNCHANGED <<mark, asked, given, step, answer>>
AgentStops ==
  /\ place = "Running" /\ asked /\ Settle("Stopped")
  /\ UNCHANGED <<mark, asked, given, step, answer>>
Settled ==
  /\ place = "Settling" /\ place' = "Ended"
  /\ UNCHANGED <<how, mark, asked, given, step, answer>>
Close ==
  /\ place \in {"Queued", "Selected", "Running"} /\ mark = "None"
  /\ mark' = IF asked THEN "Stop" ELSE "Close"
  /\ UNCHANGED <<place, how, asked, given, step, answer>>
CloseEnds ==
  /\ \/ place \in {"Queued", "Selected"} /\ mark = "Close"
     \/ place = "Running" /\ mark # "None"
  /\ End(IF mark = "Stop" THEN "Stopped" ELSE "Closed")
  /\ UNCHANGED <<mark, asked, given, step, answer>>

Stop ==
  /\ step = "Idle" /\ step' = "Look"
  /\ UNCHANGED <<place, how, mark, asked, given, answer>>
Answer(word) == step' = "Done" /\ answer' = word
Look ==
  /\ step \in {"Look", "LookAgain"}
  /\ CASE place \in {"Queued", "Ended"} ->
            /\ IF step = "Look" THEN step' = "Queue" /\ UNCHANGED answer
                                ELSE Answer("Ended")
            /\ UNCHANGED <<mark, asked>>
       [] place = "Settling" -> Answer("Ended") /\ UNCHANGED <<mark, asked>>
       [] place \in {"Selected", "Running"} /\ mark = "Close" ->
            Answer("Closed") /\ UNCHANGED <<mark, asked>>
       [] place = "Selected" /\ mark # "Close" ->
            mark' = "Stop" /\ Answer("Ok") /\ UNCHANGED asked
       [] place = "Running" /\ mark # "Close" /\ ~can ->
            Answer("Unsupported") /\ UNCHANGED <<mark, asked>>
       [] place = "Running" /\ mark # "Close" /\ can ->
            asked' = TRUE /\ step' = "Asking" /\ UNCHANGED <<mark, answer>>
  /\ UNCHANGED <<place, how, given>>
TryTheQueue ==
  /\ step = "Queue"
  /\ IF place = "Queued"
     THEN End("Stopped") /\ Answer("Ok")
     ELSE step' = "LookAgain" /\ UNCHANGED <<place, how, answer>>
  /\ UNCHANGED <<mark, asked, given>>
AgentAnswers ==
  /\ step = "Asking" /\ \E word \in {"Ok", "Undelivered"} : Answer(word)
  /\ UNCHANGED <<place, how, mark, asked, given>>

Next ==
  \/ Select \/ HandOver \/ FailBefore \/ SeeTheStop \/ Finish \/ AgentStops
  \/ Settled \/ Close \/ CloseEnds \/ Stop \/ Look \/ TryTheQueue \/ AgentAnswers
Spec == Init /\ [][Next /\ UNCHANGED can]_vars

TypeOK ==
  /\ can \in BOOLEAN /\ asked \in BOOLEAN /\ given \in BOOLEAN
  /\ mark \in {"None", "Stop", "Close"}
  /\ place \in {"Queued", "Selected", "Running", "Settling", "Ended"}
  /\ how \in {"None", "Itself", "Failed", "Stopped", "Closed"}
  /\ step \in {"Idle", "Look", "Queue", "LookAgain", "Asking", "Done"}
  /\ answer \in {"None", "Ok", "Ended", "Closed", "Unsupported", "Undelivered"}
Over == place \in {"Settling", "Ended"}
OkReachesTheTurn ==
  answer = "Ok" => Over \/ mark = "Stop" \/ asked
OkIsNeverOwed == answer = "Ok" => mark # "Close" \/ how = "Stopped"
EndedMeansEnded == answer = "Ended" => Over
StoppedBeforeMeansNeverGiven == answer = "Ok" /\ ~asked => ~given
RefusedTouchesNothing ==
  answer \in {"Closed", "Unsupported"} => ~asked /\ how # "Stopped" /\ mark # "Stop"
ClosedMeansClosing == answer = "Closed" => mark = "Close"
OnlyAStopStops == how = "Stopped" => step # "Idle"
=============================================================================
