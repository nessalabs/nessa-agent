---------------- MODULE TurnProgress ----------------
EXTENDS Naturals, FiniteSets
\* One conversation's list row: whether a turn runs, since when, and the
\* running agent's plan progress. Turns are numbered; a stamp is the turn's
\* own number, so a late answer from an older turn is visible as older.
CONSTANT MaxTurn
VARIABLES turn, phase, since, planTurn, inFlight, sTurn, sRunning, sSince, sPlan
vars == <<turn, phase, since, planTurn, inFlight, sTurn, sRunning, sSince, sPlan>>
Turns == 1..MaxTurn
Shown == <<sTurn, sRunning, sSince, sPlan>>
Init ==
  /\ turn = 0 /\ phase = "Idle" /\ since = 0 /\ planTurn = 0 /\ inFlight = {}
  /\ sTurn = 0 /\ sRunning = FALSE /\ sSince = 0 /\ sPlan = 0
Admit ==
  /\ phase = "Idle" /\ turn < MaxTurn
  /\ turn' = turn + 1 /\ phase' = "Queued" /\ planTurn' = 0
  /\ UNCHANGED <<since, inFlight>> /\ UNCHANGED Shown
Dispatch ==
  /\ phase = "Queued"
  /\ phase' = "Running" /\ since' = turn
  /\ UNCHANGED <<turn, planTurn, inFlight>> /\ UNCHANGED Shown
Finish ==
  /\ phase = "Running"
  /\ phase' = "Idle"
  /\ UNCHANGED <<turn, since, planTurn, inFlight>> /\ UNCHANGED Shown
SendPlan ==
  /\ phase = "Running"
  /\ inFlight' = inFlight \cup {turn}
  /\ UNCHANGED <<turn, phase, since, planTurn>> /\ UNCHANGED Shown
ApplyPlan(k) ==
  /\ k \in inFlight
  /\ inFlight' = inFlight \ {k}
  /\ planTurn' = IF k = turn /\ phase = "Running" THEN k ELSE planTurn
  /\ UNCHANGED <<turn, phase, since>> /\ UNCHANGED Shown
Restart ==
  /\ inFlight' = {}
  /\ UNCHANGED <<turn, phase, since, planTurn>> /\ UNCHANGED Shown
Read ==
  /\ sTurn' = turn
  /\ sRunning' = (phase = "Running")
  /\ sSince' = IF phase = "Running" THEN since ELSE 0
  /\ sPlan' = planTurn
  /\ UNCHANGED <<turn, phase, since, planTurn, inFlight>>
Next == Admit \/ Dispatch \/ Finish \/ SendPlan \/ (\E k \in Turns : ApplyPlan(k)) \/ Restart \/ Read
Spec == Init /\ [][Next]_vars
TypeOK ==
  /\ turn \in 0..MaxTurn /\ phase \in {"Idle", "Queued", "Running"}
  /\ since \in 0..MaxTurn /\ planTurn \in 0..MaxTurn /\ inFlight \subseteq Turns
  /\ sTurn \in 0..MaxTurn /\ sRunning \in BOOLEAN /\ sSince \in 0..MaxTurn /\ sPlan \in 0..MaxTurn
SinceIffRunning == (sSince # 0) <=> sRunning
SinceIsThisTurn == sRunning => sSince = sTurn
PlanIsThisTurn == sPlan # 0 => sPlan = sTurn
HeldPlanIsCurrent == planTurn # 0 => planTurn = turn
=============================================================================
