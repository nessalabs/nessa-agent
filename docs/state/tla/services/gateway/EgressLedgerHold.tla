---------------------------- MODULE EgressLedgerHold ----------------------------
EXTENDS Naturals, FiniteSets

CONSTANTS Procs, Ids, None

Fence == TRUE       \* FALSE: admit, settle and reconcile do not check the hold
NoRetake == TRUE    \* FALSE: a process whose own hold ran out takes it back and keeps serving
SettleLostAdmit == TRUE \* FALSE: an admit whose answer was lost gets no row from its process
ControlScope == TRUE

VARIABLES holder, live, running, serving, started, pending, state, ends

vars == <<holder, live, running, serving, started, pending, state, ends>>

Holds(p) == holder = p /\ live
Allowed(p) == ~Fence \/ Holds(p)

TypeOK ==
  /\ holder \in Procs \cup {None}
  /\ live \in BOOLEAN
  /\ running \in [Procs -> BOOLEAN]
  /\ serving \in [Procs -> BOOLEAN]
  /\ started \in [Procs -> BOOLEAN]
  /\ pending \in [Procs -> SUBSET Ids]
  /\ state \in [Ids -> [owner : Procs \cup {None}, at : {"free", "open", "settled", "forfeit"}]]
  /\ ends \in [Ids -> 0..3]

Init ==
  /\ holder = None
  /\ live = FALSE
  /\ running = [p \in Procs |-> FALSE]
  /\ serving = [p \in Procs |-> FALSE]
  /\ started = [p \in Procs |-> FALSE]
  /\ pending = [p \in Procs |-> {}]
  /\ state = [i \in Ids |-> [owner |-> None, at |-> "free"]]
  /\ ends = [i \in Ids |-> 0]

Start(p) ==
  /\ ~started[p]
  /\ started' = [started EXCEPT ![p] = TRUE]
  /\ running' = [running EXCEPT ![p] = TRUE]
  /\ UNCHANGED <<holder, live, serving, pending, state, ends>>

TakeHold(p) ==
  /\ running[p] /\ ~serving[p] /\ holder # p
  /\ holder = None \/ ~live
  /\ holder' = p /\ live' = TRUE
  /\ UNCHANGED <<running, serving, started, pending, state, ends>>

Reconcile(p) ==
  /\ running[p] /\ ~serving[p] /\ holder = p
  /\ Allowed(p)
  /\ state' = [i \in Ids |->
        IF state[i].at = "open" /\ state[i].owner # p
        THEN [state[i] EXCEPT !.at = "forfeit"] ELSE state[i]]
  /\ ends' = [i \in Ids |->
        IF state[i].at = "open" /\ state[i].owner # p THEN ends[i] + 1 ELSE ends[i]]
  /\ serving' = [serving EXCEPT ![p] = TRUE]
  /\ UNCHANGED <<holder, live, running, started, pending>>

Admit(p, i) ==
  /\ running[p] /\ serving[p] /\ Allowed(p)
  /\ state[i].at = "free"
  /\ state' = [state EXCEPT ![i] = [owner |-> p, at |-> "open"]]
  /\ pending' = [pending EXCEPT ![p] = @ \cup {i}]
  /\ UNCHANGED <<holder, live, running, serving, started, ends>>

AdmitLost(p, i) ==
  /\ running[p] /\ serving[p] /\ Allowed(p)
  /\ state[i].at = "free"
  /\ state' = [state EXCEPT ![i] = [owner |-> p, at |-> "open"]]
  /\ pending' = IF SettleLostAdmit THEN [pending EXCEPT ![p] = @ \cup {i}] ELSE pending
  /\ UNCHANGED <<holder, live, running, serving, started, ends>>

Settle(p, i) ==
  /\ running[p] /\ i \in pending[p]
  /\ pending' = [pending EXCEPT ![p] = @ \ {i}]
  /\ IF Allowed(p)
       THEN /\ state' = [state EXCEPT ![i].at = "settled"]
            /\ ends' = [ends EXCEPT ![i] = @ + 1]
       ELSE UNCHANGED <<state, ends>>
  /\ UNCHANGED <<holder, live, running, serving, started>>

Expire ==
  /\ live
  /\ live' = FALSE
  /\ UNCHANGED <<holder, running, serving, started, pending, state, ends>>

Renew(p) ==
  /\ running[p] /\ serving[p] /\ holder = p /\ ~live
  /\ IF NoRetake
       THEN /\ running' = [running EXCEPT ![p] = FALSE]
            /\ pending' = [pending EXCEPT ![p] = {}]
            /\ UNCHANGED live
       ELSE /\ live' = TRUE
            /\ UNCHANGED <<running, pending>>
  /\ UNCHANGED <<holder, serving, started, state, ends>>

LoseHold(p) ==
  /\ running[p] /\ serving[p] /\ holder # p
  /\ running' = [running EXCEPT ![p] = FALSE]
  /\ pending' = [pending EXCEPT ![p] = {}]
  /\ UNCHANGED <<holder, live, serving, started, state, ends>>

Crash(p) ==
  /\ running[p]
  /\ running' = [running EXCEPT ![p] = FALSE]
  /\ pending' = [pending EXCEPT ![p] = {}]
  /\ UNCHANGED <<holder, live, serving, started, state, ends>>

Next ==
  \/ \E p \in Procs :
       \/ Start(p) \/ TakeHold(p) \/ Reconcile(p) \/ Renew(p) \/ LoseHold(p) \/ Crash(p)
       \/ \E i \in Ids : Admit(p, i) \/ AdmitLost(p, i) \/ Settle(p, i)
  \/ Expire

Spec == Init /\ [][Next]_vars

\* Each permit ends with exactly one ledger row: settled by its process, or forfeited by a
\* later holder's reconcile, never both.
OneEndPerPermit == \A i \in Ids : ends[i] <= 1

\* A permit nobody can settle any more is never left open under a live holder: once its own
\* process can no longer settle it, the process stops serving, so the next holder's reconcile
\* forfeits it.
NoOrphanUnderLiveHold ==
  \A i \in Ids :
    (state[i].at = "open" /\ Holds(state[i].owner) /\ running[state[i].owner])
      => i \in pending[state[i].owner]

Witness == TRUE

=============================================================================
