---------------------------- MODULE BudgetExhausted ----------------------------
EXTENDS Naturals, FiniteSets

CONSTANTS N, None

Turns == 1..N

RecordBeforeAnswer == TRUE \* FALSE: the egress answers the agent before the leader records the refusal on the turn
KeyByTurn == TRUE     \* FALSE: a refusal marks whichever turn is running when it is read
ControlScope == TRUE

VARIABLES running, ended, refused, marked

vars == <<running, ended, refused, marked>>

Before(t) == 1..(t - 1)

TypeOK ==
  /\ running \in Turns \cup {None}
  /\ ended \in [Turns -> {"no", "ok", "failed", "stopped"}]
  /\ refused \subseteq Turns
  /\ marked \subseteq Turns

Init ==
  /\ running = None
  /\ ended = [t \in Turns |-> "no"]
  /\ refused = {}
  /\ marked = {}

Start(t) ==
  /\ running = None
  /\ ended[t] = "no"
  /\ \A u \in Before(t) : ended[u] # "no"
  /\ running' = t
  /\ UNCHANGED <<ended, refused, marked>>

Refuse(t) ==
  /\ running = t
  /\ refused' = refused \cup {t}
  /\ marked' = IF RecordBeforeAnswer THEN marked \cup {t} ELSE marked
  /\ UNCHANGED <<running, ended>>

Complete(t) ==
  /\ running = t
  /\ running' = None
  /\ ended' = [ended EXCEPT ![t] = "ok"]
  /\ UNCHANGED <<refused, marked>>

GiveUp(t) ==
  /\ running = t
  /\ running' = None
  /\ ended' = [ended EXCEPT ![t] = "failed"]
  /\ UNCHANGED <<refused, marked>>

Notice(t) ==
  /\ t \in refused
  /\ IF KeyByTurn
       THEN marked' = marked \cup {t}
       ELSE /\ running # None
            /\ marked' = marked \cup {running}
  /\ UNCHANGED <<running, ended, refused>>

Stop(t) ==
  /\ running = t
  /\ t \in marked
  /\ running' = None
  /\ ended' = [ended EXCEPT ![t] = "stopped"]
  /\ UNCHANGED <<refused, marked>>

Next == \E t \in Turns :
  Start(t) \/ Refuse(t) \/ Complete(t) \/ GiveUp(t) \/ Notice(t) \/ Stop(t)

Spec == Init /\ [][Next]_vars

Shown(t) == ended[t] \in {"failed", "stopped"} /\ t \in marked

BudgetRefusedEndsExhausted ==
  \A t \in Turns : (ended[t] \in {"failed", "stopped"} /\ t \in refused) => t \in marked

NoExhaustedWithoutRefusal ==
  \A t \in Turns : t \in marked => t \in refused

Witness == TRUE
==============================================================================
