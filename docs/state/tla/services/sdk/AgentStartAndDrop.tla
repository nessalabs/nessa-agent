---------------- MODULE AgentStartAndDrop ----------------
\* Opening an agent, starting its program, and what is left when its caller goes
\* away. `held` is whether anything that can answer a review is left: an Agent,
\* one of its views, or a failed start that still carries the Agent. A Turn does
\* not count. `start` is the answer of the call that starts the program. One turn
\* stands for the work; AgentHandles follows closes in full.
VARIABLES start, life, proc, turn, held, saved
vars == <<start, life, proc, turn, held, saved>>
Live == {"Queued", "Running", "Review"}
Before == {"Opened", "Starting"}
Init ==
  /\ start = "No" /\ life = "Opened" /\ proc = "None" /\ turn = "None"
  /\ held = TRUE /\ saved = FALSE
Begin ==
  /\ held /\ life = "Opened" /\ life' = "Starting" /\ start' = "Waiting"
  /\ UNCHANGED <<proc, turn, held, saved>>
ProgramStarts ==
  /\ life = "Starting" /\ proc = "None" /\ proc' = "Up" /\ UNCHANGED <<start, life, turn, held, saved>>
Ready ==
  /\ life = "Starting" /\ proc = "Up" /\ life' = "Open"
  /\ start' = (IF held THEN "Ok" ELSE "Gone")
  /\ UNCHANGED <<proc, turn, held, saved>>
StartFails ==
  /\ life = "Starting" /\ life' = "Closing"
  /\ turn' = (IF turn \in Live THEN "Ended" ELSE turn)
  /\ UNCHANGED <<start, proc, held, saved>>
AskClose ==
  /\ held /\ life \in Before \cup {"Open"} /\ life' = "Closing"
  /\ turn' = (IF turn \in Live THEN "Ended" ELSE turn)
  /\ UNCHANGED <<start, proc, held, saved>>
Send ==
  /\ held /\ life \in Before \cup {"Open"} /\ turn = "None" /\ turn' = "Queued"
  /\ UNCHANGED <<start, life, proc, held, saved>>
Dispatch ==
  /\ life = "Open" /\ turn = "Queued" /\ turn' = "Running" /\ UNCHANGED <<start, life, proc, held, saved>>
AskReview ==
  /\ life = "Open" /\ turn = "Running" /\ turn' = "Review" /\ UNCHANGED <<start, life, proc, held, saved>>
Answer ==
  /\ held /\ turn = "Review" /\ turn' = "Running" /\ UNCHANGED <<start, life, proc, held, saved>>
DeclineUnheld ==
  /\ ~held /\ turn = "Review" /\ turn' = "Running" /\ UNCHANGED <<start, life, proc, held, saved>>
Finish ==
  /\ life = "Open" /\ turn = "Running" /\ turn' = "Ended" /\ UNCHANGED <<start, life, proc, held, saved>>
CallerGoes ==
  /\ held /\ held' = FALSE /\ start' = (IF start = "Failed" THEN "Gone" ELSE start)
  /\ UNCHANGED <<life, proc, turn, saved>>
\* Nobody is left to start the program, so a message that waits for it stays owed.
UnheldUnstarted ==
  /\ ~held /\ life = "Opened" /\ life' = "Closing"
  /\ turn' = (IF turn = "Queued" THEN "Owed" ELSE turn)
  /\ UNCHANGED <<start, proc, held, saved>>
Unheld ==
  /\ ~held /\ life = "Open" /\ turn \notin Live /\ life' = "Closing"
  /\ UNCHANGED <<start, proc, turn, held, saved>>
Release ==
  /\ life = "Closing" /\ proc = "Up" /\ proc' = "Down" /\ UNCHANGED <<start, life, turn, held, saved>>
Record ==
  /\ life = "Closing" /\ ~saved /\ saved' = TRUE /\ UNCHANGED <<start, life, proc, turn, held>>
Told == IF start = "Waiting" THEN (IF held THEN "Failed" ELSE "Gone") ELSE start
Closes ==
  /\ life = "Closing" /\ proc # "Up" /\ saved /\ life' = "Closed" /\ start' = Told
  /\ UNCHANGED <<proc, turn, held, saved>>
FailureKeepsAgent == held
CleanupFails ==
  /\ life = "Closing" /\ (proc = "Up" \/ ~saved) /\ life' = "Stuck" /\ start' = Told
  /\ held' = FailureKeepsAgent /\ UNCHANGED <<proc, turn, saved>>
Cleanup == Release \/ Record \/ Closes \/ CleanupFails
Retry ==
  /\ held /\ life = "Stuck" /\ life' = "Closing" /\ UNCHANGED <<start, proc, turn, held, saved>>
Next ==
  \/ Begin \/ ProgramStarts \/ Ready \/ StartFails \/ AskClose \/ Send \/ Dispatch
  \/ AskReview \/ Answer \/ DeclineUnheld \/ Finish \/ CallerGoes \/ UnheldUnstarted
  \/ Unheld \/ Cleanup \/ Retry
Fairness ==
  /\ WF_vars(ProgramStarts \/ Ready \/ StartFails) /\ WF_vars(Dispatch) /\ SF_vars(Finish)
  /\ WF_vars(DeclineUnheld) /\ WF_vars(UnheldUnstarted \/ Unheld) /\ WF_vars(Cleanup)
Spec == Init /\ [][Next]_vars /\ Fairness

TypeOK ==
  /\ start \in {"No", "Waiting", "Ok", "Failed", "Gone"}
  /\ life \in Before \cup {"Open", "Closing", "Stuck", "Closed"}
  /\ proc \in {"None", "Up", "Down"} /\ turn \in {"None", "Ended", "Owed", "Cut"} \cup Live
  /\ held \in BOOLEAN /\ saved \in BOOLEAN
OkMeansUsable == (life = "Open" => proc = "Up") /\ (start = "Ok" => life \notin Before)
FailedStartSaysWhatIsLeft == start = "Failed" /\ proc = "Up" => life \in {"Closing", "Stuck"}
FailedStartCanBeEnded == start = "Failed" /\ life = "Stuck" => held
ClosedLeavesNothing == life = "Closed" => proc # "Up" /\ saved
WorkKeepsTheAgent == turn \in Live => life \in Before \cup {"Open"}
LeavingCutsNothing == turn # "Cut"
StartCanAnswer == start = "Waiting" => life \in {"Starting", "Closing"}
LeftAgentCanGo ==
  ~held /\ life \in {"Opened", "Open"} =>
    ENABLED (Dispatch \/ Finish \/ DeclineUnheld \/ UnheldUnstarted \/ Unheld)
StartAnswers == (start = "Waiting") ~> (start # "Waiting")
LeftAgentGoes == (~held) ~> (life \in {"Closed", "Stuck"})
=============================================================================
