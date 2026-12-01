---------------- MODULE TurnProgress ----------------
EXTENDS Naturals, FiniteSets
\* One conversation's list row: whether a turn runs, since when, and the
\* running agent's plan progress. Turns are numbered; a stamp is the turn's
\* own number, so a late answer from an older turn is visible as older.
\* A turn is an invocation that runs as its own execution: a steering
\* message dispatched on its own is one, one injected into a running turn is
\* part of that turn. The row describes the running turn, or else the newest
\* admitted one; `waiting` is a turn admitted behind the running one.
CONSTANT MaxTurn
VARIABLES turn, phase, since, planTurn, inFlight, waiting, sTurn, sRunning, sSince, sPlan
vars == <<turn, phase, since, planTurn, inFlight, waiting, sTurn, sRunning, sSince, sPlan>>
Turns == 1..MaxTurn
Shown == <<sTurn, sRunning, sSince, sPlan>>
Init ==
  /\ turn = 0 /\ phase = "Idle" /\ since = 0 /\ planTurn = 0 /\ inFlight = {} /\ waiting = 0
  /\ sTurn = 0 /\ sRunning = FALSE /\ sSince = 0 /\ sPlan = 0
Admit ==
  /\ phase = "Idle" /\ turn < MaxTurn
  /\ turn' = turn + 1 /\ phase' = "Queued" /\ planTurn' = 0
  /\ UNCHANGED <<since, inFlight, waiting>> /\ UNCHANGED Shown
QueueBehind ==
  /\ phase = "Running" /\ waiting = 0 /\ turn < MaxTurn
  /\ waiting' = turn + 1
  /\ UNCHANGED <<turn, phase, since, planTurn, inFlight>> /\ UNCHANGED Shown
Dispatch ==
  /\ phase = "Queued"
  /\ phase' = "Running" /\ since' = turn
  /\ UNCHANGED <<turn, planTurn, inFlight, waiting>> /\ UNCHANGED Shown
Finish ==
  /\ phase = "Running"
  /\ IF waiting # 0
       THEN /\ turn' = waiting /\ phase' = "Queued" /\ planTurn' = 0 /\ waiting' = 0
       ELSE /\ phase' = "Idle" /\ UNCHANGED <<turn, planTurn, waiting>>
  /\ UNCHANGED <<since, inFlight>> /\ UNCHANGED Shown
SendPlan ==
  /\ phase = "Running"
  /\ inFlight' = inFlight \cup {turn}
  /\ UNCHANGED <<turn, phase, since, planTurn, waiting>> /\ UNCHANGED Shown
ApplyPlan(k) ==
  /\ k \in inFlight
  /\ inFlight' = inFlight \ {k}
  /\ planTurn' = IF k = turn /\ phase = "Running" THEN k ELSE planTurn
  /\ UNCHANGED <<turn, phase, since, waiting>> /\ UNCHANGED Shown
Restart ==
  /\ inFlight' = {}
  /\ UNCHANGED <<turn, phase, since, planTurn, waiting>> /\ UNCHANGED Shown
Read ==
  /\ sTurn' = turn
  /\ sRunning' = (phase = "Running")
  /\ sSince' = IF phase = "Running" THEN since ELSE 0
  /\ sPlan' = planTurn
  /\ UNCHANGED <<turn, phase, since, planTurn, inFlight, waiting>>
Next == Admit \/ QueueBehind \/ Dispatch \/ Finish \/ SendPlan \/ (\E k \in Turns : ApplyPlan(k)) \/ Restart \/ Read
Spec == Init /\ [][Next]_vars
TypeOK ==
  /\ turn \in 0..MaxTurn /\ phase \in {"Idle", "Queued", "Running"}
  /\ since \in 0..MaxTurn /\ planTurn \in 0..MaxTurn /\ inFlight \subseteq Turns
  /\ waiting \in 0..MaxTurn
  /\ sTurn \in 0..MaxTurn /\ sRunning \in BOOLEAN /\ sSince \in 0..MaxTurn /\ sPlan \in 0..MaxTurn
SinceIffRunning == (sSince # 0) <=> sRunning
SinceIsThisTurn == sRunning => sSince = sTurn
PlanIsThisTurn == sPlan # 0 => sPlan = sTurn
HeldPlanIsCurrent == planTurn # 0 => planTurn = turn
=============================================================================
