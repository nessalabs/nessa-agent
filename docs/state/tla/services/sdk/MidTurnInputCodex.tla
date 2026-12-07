---------------- MODULE MidTurnInputCodex ----------------
EXTENDS Naturals, Sequences, FiniteSets
\* Finite safety abstraction of one ACP binding session; stuttering and incomplete operations are allowed.
CONSTANTS N, Vendor, Pipe
VARIABLES st, join, turn, cur, steer, steerDoubt, doubt, nAsk, aAsk,
          aTurn, aKind, aInputs, aCancelled, aLater, out, leaked, folded
vars == <<st, join, turn, cur, steer, steerDoubt, doubt, nAsk, aAsk,
          aTurn, aKind, aInputs, aCancelled, aLater, out, leaked, folded>>
nessaVars == <<st, join, turn, cur, steer, steerDoubt, doubt, nAsk, leaked>>
adapterVars == <<aAsk, aTurn, aKind, aInputs, aCancelled, aLater>>
Msgs == 1..N
Ended == {"Answered", "Cancelled"}
States == {"Unsent", "Queued", "Held", "SteerSent", "Prompted", "Injected", "Answered", "Cancelled"}
Init ==
  /\ st = [m \in Msgs |-> IF m # 2 THEN "Queued" ELSE "Unsent"] /\ join = [m \in Msgs |-> 0]
  /\ turn = "Idle" /\ cur = 0 /\ steer = 0 /\ steerDoubt = FALSE /\ doubt = FALSE
  /\ nAsk = FALSE /\ aAsk = FALSE
  /\ aTurn = 0 /\ aKind = "none" /\ aInputs = {} /\ aCancelled = FALSE /\ aLater = {}
  /\ out = << >> /\ leaked = FALSE /\ folded = FALSE
Emit(r) == Len(out) < Pipe /\ out' = Append(out, r)

Type(m) ==
  /\ st[m] = "Unsent" /\ turn = "Running"
  /\ st' = [st EXCEPT ![m] = "Held"] /\ join' = [join EXCEPT ![m] = cur]
  /\ UNCHANGED <<turn, cur, steer, steerDoubt, doubt, nAsk, leaked, folded, out>>
  /\ UNCHANGED adapterVars

Dispatch(m) ==
  /\ turn = "Idle" /\ steer = 0 /\ st[m] = "Queued"
  /\ \A k \in Msgs : st[k] = "Queued" => m <= k
  /\ st' = [st EXCEPT ![m] = "Prompted"] /\ join' = [join EXCEPT ![m] = 0]
  /\ turn' = "Running" /\ cur' = m
  /\ folded' = (folded \/ aTurn # 0)
  /\ IF aTurn = 0
       THEN aTurn' = m /\ aKind' = "nessa" /\ aInputs' = {m} /\ aCancelled' = FALSE
       ELSE aInputs' = aInputs \cup {m} /\ UNCHANGED <<aTurn, aKind, aCancelled>>
  /\ UNCHANGED <<steer, steerDoubt, doubt, nAsk, leaked, out, aAsk, aLater>>

SendSteer(m) ==
  /\ st[m] = "Held" /\ join[m] = cur /\ turn = "Running" /\ steer = 0 /\ ~nAsk
  /\ st' = [st EXCEPT ![m] = "SteerSent"] /\ steer' = m /\ steerDoubt' = FALSE
  /\ UNCHANGED <<join, turn, cur, doubt, nAsk, leaked, folded, out>>
  /\ UNCHANGED adapterVars

PendingReply == \E i \in 1..Len(out) : out[i].k = "reply"
TakeSteer ==
  /\ steer # 0 /\ ~PendingReply /\ steer \notin aInputs \cup aLater
  /\ \/ /\ aTurn # 0
        /\ IF Vendor = "claude" /\ (aAsk \/ aCancelled \/ aKind = "orphan")
             THEN aLater' = aLater \cup {steer} /\ UNCHANGED aInputs
             ELSE aInputs' = aInputs \cup {steer} /\ UNCHANGED aLater
        /\ Emit([k |-> "reply", v |-> "injected"])
        /\ UNCHANGED <<aTurn, aKind, aCancelled>>
     \/ /\ aTurn = 0 /\ Vendor = "claude"
        /\ Emit([k |-> "reply", v |-> "promptRequired"])
        /\ UNCHANGED <<aTurn, aKind, aInputs, aCancelled, aLater>>
     \/ /\ aTurn = 0 /\ Vendor = "codex"
        /\ aTurn' = steer /\ aKind' = "detached" /\ aInputs' = {steer} /\ aCancelled' = FALSE
        /\ Emit([k |-> "reply", v |-> "started"])
        /\ UNCHANGED aLater
  /\ UNCHANGED <<nessaVars, aAsk, folded>>

AdapterAsk ==
  /\ aTurn # 0 /\ aKind # "orphan" /\ ~aCancelled /\ ~aAsk
  /\ aAsk' = TRUE /\ Emit([k |-> "ask", v |-> aTurn])
  /\ UNCHANGED <<nessaVars, aTurn, aKind, aInputs, aCancelled, aLater, folded>>

Answer ==
  /\ nAsk /\ nAsk' = FALSE /\ aAsk' = FALSE
  /\ UNCHANGED <<st, join, turn, cur, steer, steerDoubt, doubt, leaked,
                 aTurn, aKind, aInputs, aCancelled, aLater, out, folded>>

Output(src) ==
  /\ src \in aInputs /\ ~aAsk /\ ~(aKind = "nessa" /\ src = aTurn)
  /\ Emit([k |-> "output", v |-> src])
  /\ UNCHANGED <<nessaVars, adapterVars, folded>>

Finish ==
  /\ aTurn # 0 /\ ~aAsk
  /\ IF aKind = "nessa"
       THEN Emit([k |-> "resp", v |-> IF aCancelled THEN "cancelled" ELSE "end"])
       ELSE UNCHANGED out
  /\ IF aLater # {}
       THEN \E l \in aLater : aTurn' = l /\ aKind' = "orphan" /\ aInputs' = {l} /\ aLater' = aLater \ {l}
       ELSE aTurn' = 0 /\ aKind' = "none" /\ aInputs' = {} /\ UNCHANGED aLater
  /\ aCancelled' = FALSE
  /\ UNCHANGED <<nessaVars, aAsk, folded>>

Stop ==
  /\ turn = "Running"
  /\ turn' = "Stopping" /\ nAsk' = FALSE /\ aAsk' = FALSE
  /\ aCancelled' = (aTurn # 0 /\ aKind # "orphan")
  /\ st' = [m \in Msgs |-> IF join[m] = cur /\ st[m] \in {"Held", "SteerSent"} THEN "Cancelled" ELSE st[m]]
  /\ UNCHANGED <<join, cur, steer, steerDoubt, doubt, leaked, folded, out,
                 aTurn, aKind, aInputs, aLater>>

Settle(t, how) ==
  [m \in Msgs |-> IF (m = t \/ join[m] = t) /\ st[m] \in {"Prompted", "Injected"} THEN how
                  ELSE IF join[m] = t /\ st[m] = "Held" THEN "Queued"
                  ELSE st[m]]

ReadOutput(r) ==
  /\ leaked' = (leaked \/ (turn = "Running" /\ r.v # cur /\ join[r.v] # cur))
  /\ UNCHANGED <<st, join, turn, cur, steer, steerDoubt, doubt, nAsk, aAsk>>
ReadAsk(r) ==
  /\ IF turn = "Running" /\ r.v = cur
       THEN nAsk' = TRUE /\ UNCHANGED aAsk
       ELSE aAsk' = FALSE /\ UNCHANGED nAsk
  /\ steerDoubt' = (steerDoubt \/ steer # 0)
  /\ UNCHANGED <<st, join, turn, cur, steer, doubt, leaked>>
ReadResp(r) ==
  /\ turn' = (IF doubt THEN "Resetting" ELSE "Idle")
  /\ cur' = 0
  /\ st' = Settle(cur, IF r.v = "end" /\ turn = "Running" THEN "Answered" ELSE "Cancelled")
  /\ nAsk' = FALSE
  /\ UNCHANGED <<join, steer, steerDoubt, doubt, leaked, aAsk>>
ReadReply(r) ==
  /\ steer' = 0 /\ steerDoubt' = FALSE
  /\ LET s == steer
         dropped == st[s] = "Cancelled"
         live == turn = "Running" /\ cur = join[s] IN
     CASE r.v = "injected" ->
            IF dropped THEN (UNCHANGED <<st, join, cur>> /\ doubt' = TRUE
                 /\ turn' = (IF turn = "Idle" THEN "Resetting" ELSE turn))
            ELSE IF live THEN (st' = [st EXCEPT ![s] = "Injected"] /\ doubt' = (doubt \/ steerDoubt)
                 /\ UNCHANGED <<join, turn, cur>>)
            ELSE (st' = [st EXCEPT ![s] = "Queued"] /\ join' = [join EXCEPT ![s] = 0]
                 /\ turn' = (IF turn = "Idle" THEN "Resetting" ELSE turn) /\ doubt' = TRUE /\ UNCHANGED cur)
       [] r.v = "promptRequired" ->
            /\ IF dropped THEN UNCHANGED <<st, join>>
               ELSE (st' = [st EXCEPT ![s] = "Queued"] /\ join' = [join EXCEPT ![s] = 0])
            /\ UNCHANGED <<turn, cur, doubt>>
       [] r.v = "started" ->
            /\ IF dropped THEN UNCHANGED <<st, join>>
               ELSE (st' = [st EXCEPT ![s] = "Queued"] /\ join' = [join EXCEPT ![s] = 0])
            /\ turn' = (IF turn = "Idle" THEN "Resetting" ELSE turn)
            /\ doubt' = TRUE /\ UNCHANGED cur
  /\ UNCHANGED <<nAsk, leaked, aAsk>>

Read ==
  /\ out # << >> /\ out' = Tail(out)
  /\ LET r == Head(out) IN
       CASE r.k = "output" -> ReadOutput(r)
         [] r.k = "ask" -> ReadAsk(r)
         [] r.k = "resp" -> ReadResp(r)
         [] r.k = "reply" -> ReadReply(r)
  /\ UNCHANGED <<aTurn, aKind, aInputs, aCancelled, aLater, folded>>

Reset ==
  /\ turn = "Resetting" /\ steer = 0
  /\ turn' = "Idle" /\ doubt' = FALSE /\ nAsk' = FALSE
  /\ aAsk' = FALSE /\ aTurn' = 0 /\ aKind' = "none" /\ aInputs' = {} /\ aCancelled' = FALSE /\ aLater' = {}
  /\ out' = << >>
  /\ UNCHANGED <<st, join, cur, steer, steerDoubt, leaked, folded>>

Next ==
  /\ ~folded /\ ~leaked
  /\ \/ \E m \in Msgs : Type(m) \/ Dispatch(m) \/ SendSteer(m) \/ Output(m)
     \/ TakeSteer \/ AdapterAsk \/ Answer \/ Finish \/ Stop \/ Read \/ Reset
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ st \in [Msgs -> States] /\ join \in [Msgs -> 0..N]
  /\ turn \in {"Idle", "Running", "Stopping", "Resetting"} /\ cur \in 0..N /\ steer \in 0..N
NoFold == ~folded
NoLeak == ~leaked
NothingStranded ==
  (turn = "Idle" /\ steer = 0) => \A m \in Msgs : st[m] \in Ended \cup {"Unsent", "Queued"}
OneSteerAtATime == Cardinality({m \in Msgs : st[m] = "SteerSent"}) <= 1
=============================================================================
