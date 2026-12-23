---------------- MODULE AgentStartAndDrop ----------------
\* Starting an agent, and what is left when its caller goes away. `held` is
\* whether a caller still waits for start or holds an Agent or Turn handle.
\* One turn stands for the work; AgentHandles follows an asked-for close.
VARIABLES start, life, proc, turn, held, saved
vars == <<start, life, proc, turn, held, saved>>
Live == {"Queued", "Running", "Review"}
Init ==
  /\ start = "Waiting" /\ life = "Starting" /\ proc = "None" /\ turn = "None"
  /\ held = TRUE /\ saved = FALSE
ProgramStarts ==
  /\ life = "Starting" /\ proc = "None" /\ proc' = "Up" /\ UNCHANGED <<start, life, turn, held, saved>>
Ready ==
  /\ life = "Starting" /\ proc = "Up" /\ life' = "Open"
  /\ start' = (IF held THEN "Ok" ELSE "Gone")
  /\ UNCHANGED <<proc, turn, held, saved>>
StartFails ==
  /\ life = "Starting" /\ life' = "Closing" /\ UNCHANGED <<start, proc, turn, held, saved>>
Send ==
  /\ held /\ life = "Open" /\ turn = "None" /\ turn' = "Queued"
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
  /\ life = "Open" /\ turn = "Running" /\ turn' = "Done" /\ UNCHANGED <<start, life, proc, held, saved>>
CallerGoes ==
  /\ held /\ held' = FALSE /\ UNCHANGED <<start, life, proc, turn, saved>>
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
CleanupFails ==
  /\ life = "Closing" /\ (proc = "Up" \/ ~saved) /\ life' = "Stuck" /\ start' = Told
  /\ UNCHANGED <<proc, turn, held, saved>>
Cleanup == Release \/ Record \/ Closes \/ CleanupFails
Retry ==
  /\ held /\ life = "Stuck" /\ life' = "Closing" /\ UNCHANGED <<start, proc, turn, held, saved>>
Next ==
  \/ ProgramStarts \/ Ready \/ StartFails \/ Send \/ Dispatch \/ AskReview \/ Answer
  \/ DeclineUnheld \/ Finish \/ CallerGoes \/ Unheld \/ Cleanup \/ Retry
Fairness ==
  /\ WF_vars(ProgramStarts \/ Ready \/ StartFails) /\ WF_vars(Dispatch) /\ SF_vars(Finish)
  /\ WF_vars(DeclineUnheld) /\ WF_vars(Unheld) /\ WF_vars(Cleanup)
Spec == Init /\ [][Next]_vars /\ Fairness

TypeOK ==
  /\ start \in {"Waiting", "Ok", "Failed", "Gone"}
  /\ life \in {"Starting", "Open", "Closing", "Stuck", "Closed"}
  /\ proc \in {"None", "Up", "Down"} /\ turn \in {"None", "Done", "Cut"} \cup Live
  /\ held \in BOOLEAN /\ saved \in BOOLEAN
OkMeansUsable == start = "Ok" => proc # "None"
FailedStartSaysWhatIsLeft == start = "Failed" /\ proc = "Up" => life \in {"Closing", "Stuck"}
ClosedLeavesNothing == life = "Closed" => proc # "Up" /\ saved
WorkKeepsTheAgent == turn \in Live => life = "Open"
LeavingCutsNothing == turn # "Cut"
StartCanAnswer == start = "Waiting" => life \in {"Starting", "Closing"}
LeftAgentCanGo ==
  ~held /\ life = "Open" => ENABLED (Dispatch \/ Finish \/ DeclineUnheld \/ Unheld)
StartAnswers == (start = "Waiting") ~> (start # "Waiting")
LeftAgentGoes == (~held) ~> (life \in {"Closed", "Stuck"})
=============================================================================
