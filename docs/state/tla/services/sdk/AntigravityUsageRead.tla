---- MODULE AntigravityUsageRead ----
(***************************************************************************)
(* One `agy usage` read shared by every turn of an account waiting on it.  *)
(*                                                                         *)
(* A turn that failed with agy's limit text waits on the account's read: *)
(* it joins the read in flight, or starts one. A waiter whose worker goes *)
(* away detaches; the read is killed only when its last waiter left. An    *)
(* answer or a failure settles every turn still waiting, and nothing is    *)
(* kept after it. Each flag below is one rule; the probes turn each off.   *)
(***************************************************************************)
EXTENDS Naturals

CONSTANTS Turns, MaxReads

JoinRunningRead == TRUE
LeaveDetaches == TRUE
KillOnlyWhenLast == TRUE

VARIABLES turn, read, running, started, limits

vars == <<turn, read, running, started, limits>>

Witness == TRUE
ControlScope == TRUE

TypeOK ==
  /\ turn \in [Turns -> {"idle", "waiting", "answered", "unknown", "killed", "left"}]
  /\ read \in [Turns -> BOOLEAN]
  /\ running \in 0..2
  /\ started \in 0..MaxReads
  /\ limits \in 0..MaxReads

Init ==
  /\ turn = [t \in Turns |-> "idle"]
  /\ read = [t \in Turns |-> FALSE]
  /\ running = 0
  /\ started = 0
  /\ limits = 0

Waiting == {t \in Turns : turn[t] = "waiting"}
\* The turns a read in flight will answer.
Waiters == {t \in Turns : read[t]}

\* A turn fails with agy's limit text and waits on the account's read.
Fail(t) ==
  /\ turn[t] = "idle"
  /\ limits < MaxReads
  /\ limits' = limits + 1
  /\ turn' = [turn EXCEPT ![t] = "waiting"]
  /\ read' = [read EXCEPT ![t] = TRUE]
  /\ IF running > 0 /\ JoinRunningRead
       THEN UNCHANGED <<running, started>>
       ELSE /\ running' = running + 1
            /\ started' = started + 1

\* A waiting turn's worker goes away (its chat's agent session is torn down).
Leave(t) ==
  /\ turn[t] = "waiting"
  /\ LET others == Waiters \ {t} IN
     IF KillOnlyWhenLast
       THEN /\ turn' = [turn EXCEPT ![t] = "left"]
            /\ read' = IF LeaveDetaches THEN [read EXCEPT ![t] = FALSE] ELSE read
            /\ running' = IF others = {} THEN 0 ELSE running
       \* The read is killed with the turn: the others lose it.
       ELSE /\ read' = [u \in Turns |-> FALSE]
            /\ running' = 0
            /\ turn' = [u \in Turns |-> IF u = t THEN "left"
                                         ELSE IF u \in others THEN "killed" ELSE turn[u]]
  /\ UNCHANGED <<started, limits>>

\* The read answers: every turn on it gets the buckets.
Answer ==
  /\ running > 0
  /\ running' = running - 1
  /\ turn' = [t \in Turns |-> IF read[t] /\ turn[t] # "idle" THEN "answered" ELSE turn[t]]
  /\ read' = [t \in Turns |-> FALSE]
  /\ UNCHANGED <<started, limits>>

\* The read fails or times out: every turn on it is an Unknown limit.
ReadFails ==
  /\ running > 0
  /\ running' = running - 1
  /\ turn' = [t \in Turns |-> IF read[t] /\ turn[t] = "waiting" THEN "unknown" ELSE turn[t]]
  /\ read' = [t \in Turns |-> FALSE]
  /\ UNCHANGED <<started, limits>>

Next ==
  \/ Answer
  \/ ReadFails
  \/ \E t \in Turns : Fail(t) \/ Leave(t)

Spec == Init /\ [][Next]_vars /\ WF_vars(Answer \/ ReadFails)

\* At most one read in flight for the account.
OneReadInFlight == running <= 1

\* Never more reads than limits.
ReadsBounded == started <= limits

\* One waiter going away never takes the read from another.
NoCollateral == \A t \in Turns : turn[t] # "killed"

\* An answer never lands on a turn whose worker went away first.
AnsweredWereWaiting == \A t \in Turns : read[t] => turn[t] = "waiting"

\* Every waiting turn is settled.
WaitersSettle == \A t \in Turns : turn[t] = "waiting" ~> turn[t] # "waiting"

====
