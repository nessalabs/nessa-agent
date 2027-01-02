---------------- MODULE MidTurnInputWide ----------------
EXTENDS Naturals, Sequences, FiniteSets
\* Finite safety abstraction of one ACP binding session; stuttering and incomplete operations are allowed.
CONSTANTS N, Vendor, Pipe
VARIABLES st, join, turn, cur, steer, steered, owed, nAsk,
          aAsk, aTurn, aKind, aInputs, aCancelled, aLater, aReply,
          out, ran, leaked, folded, given, regiven
vars == <<st, join, turn, cur, steer, steered, owed, nAsk,
          aAsk, aTurn, aKind, aInputs, aCancelled, aLater, aReply,
          out, ran, leaked, folded, given, regiven>>
adapterVars == <<aAsk, aTurn, aKind, aInputs, aCancelled, aLater, aReply>>
Msgs == 1..N
Ended == {"Answered", "Cancelled", "Failed"}
States == {"Unsent", "Queued", "Held", "SteerSent", "Prompted", "Injected", "Answered", "Cancelled", "Failed"}
Init ==
  /\ st = [m \in Msgs |-> IF m = 1 THEN "Queued" ELSE "Unsent"] /\ join = [m \in Msgs |-> 0]
  /\ turn = "Idle" /\ cur = 0 /\ steer = 0 /\ steered = FALSE /\ owed = FALSE /\ nAsk = FALSE
  /\ aAsk = FALSE /\ aTurn = 0 /\ aKind = "none" /\ aInputs = {} /\ aCancelled = FALSE
  /\ aLater = {} /\ aReply = <<>>
  /\ out = << >> /\ ran = {} /\ leaked = FALSE /\ folded = FALSE /\ given = {} /\ regiven = FALSE
Emit(r) == Len(out) < Pipe /\ out' = Append(out, r)

Type(m) ==
  /\ st[m] = "Unsent" /\ \A k \in Msgs : k < m => st[k] # "Unsent"
  /\ IF turn = "Running"
       THEN st' = [st EXCEPT ![m] = "Held"] /\ join' = [join EXCEPT ![m] = cur]
       ELSE st' = [st EXCEPT ![m] = "Queued"] /\ UNCHANGED join
  /\ UNCHANGED <<turn, cur, steer, steered, owed, nAsk, out, ran, leaked, folded>>
  /\ UNCHANGED adapterVars
  /\ UNCHANGED <<given, regiven>>

Dispatch(m) ==
  /\ turn = "Idle" /\ steer = 0 /\ ~owed /\ st[m] = "Queued"
  /\ \A k \in Msgs : st[k] = "Queued" => m <= k
  /\ st' = [st EXCEPT ![m] = "Prompted"] /\ join' = [join EXCEPT ![m] = 0]
  /\ turn' = "Running" /\ cur' = m /\ steered' = FALSE
  /\ folded' = (folded \/ aTurn # 0)
  /\ given' = given \cup {m} /\ regiven' = (regiven \/ m \in given)
  /\ IF aTurn = 0
       THEN aTurn' = m /\ aKind' = "nessa" /\ aInputs' = {m} /\ aCancelled' = FALSE
       ELSE aInputs' = aInputs \cup {m} /\ UNCHANGED <<aTurn, aKind, aCancelled>>
  /\ UNCHANGED <<steer, owed, nAsk, out, ran, leaked, aAsk, aLater, aReply>>

SendSteer(m) ==
  /\ st[m] = "Held" /\ join[m] = cur /\ turn = "Running" /\ steer = 0 /\ ~nAsk
  /\ st' = [st EXCEPT ![m] = "SteerSent"] /\ steer' = m /\ steered' = TRUE
  /\ UNCHANGED <<join, turn, cur, owed, nAsk, out, ran, leaked, folded>>
  /\ UNCHANGED adapterVars
  /\ UNCHANGED <<given, regiven>>

TakeSteer ==
  /\ steer # 0 /\ aReply = <<>>
  /\ steer \notin aInputs \cup aLater /\ \A i \in 1..Len(out) : out[i].k # "reply"
  /\ \/ /\ aTurn # 0
        /\ IF Vendor = "claude"
             THEN aLater' = aLater \cup {steer} /\ UNCHANGED aInputs
             ELSE aInputs' = aInputs \cup {steer} /\ UNCHANGED aLater
        /\ aReply' = <<steer, "injected">>
        /\ UNCHANGED <<aTurn, aKind, aCancelled>>
     \/ /\ aTurn = 0 /\ Vendor = "claude"
        /\ aReply' = <<steer, "promptRequired">>
        /\ UNCHANGED <<aTurn, aKind, aInputs, aCancelled, aLater>>
     \/ /\ aTurn = 0 /\ Vendor = "codex"
        /\ aTurn' = steer /\ aKind' = "detached" /\ aInputs' = {steer} /\ aCancelled' = FALSE
        /\ aReply' = <<steer, "started">>
        /\ UNCHANGED aLater
  /\ UNCHANGED <<st, join, turn, cur, steer, steered, owed, nAsk, out, ran, leaked, folded, aAsk>>
  /\ given' = (IF aTurn # 0 \/ Vendor = "codex" THEN given \cup {steer} ELSE given)
  /\ UNCHANGED regiven

Reply ==
  /\ aReply # <<>>
  /\ Emit([k |-> "reply", id |-> aReply[1], v |-> aReply[2]])
  /\ aReply' = <<>>
  /\ UNCHANGED <<st, join, turn, cur, steer, steered, owed, nAsk, ran, leaked, folded,
                 aAsk, aTurn, aKind, aInputs, aCancelled, aLater>>
  /\ UNCHANGED <<given, regiven>>

AdapterAsk ==
  /\ aTurn # 0 /\ aKind \in {"nessa", "detached"} /\ ~aCancelled /\ ~aAsk
  /\ aAsk' = TRUE /\ Emit([k |-> "ask", id |-> aTurn, v |-> "ask"])
  /\ UNCHANGED <<st, join, turn, cur, steer, steered, owed, nAsk, ran, leaked, folded,
                 aTurn, aKind, aInputs, aCancelled, aLater, aReply>>
  /\ UNCHANGED <<given, regiven>>

Answer ==
  /\ nAsk /\ nAsk' = FALSE
  /\ UNCHANGED <<st, join, turn, cur, steer, steered, owed, out, ran, leaked, folded>>
  /\ UNCHANGED adapterVars
  /\ UNCHANGED <<given, regiven>>

TakeAnswer ==
  /\ aAsk /\ ~nAsk /\ \A i \in 1..Len(out) : out[i].k # "ask"
  /\ aAsk' = FALSE
  /\ UNCHANGED <<st, join, turn, cur, steer, steered, owed, nAsk, out, ran, leaked, folded,
                 aTurn, aKind, aInputs, aCancelled, aLater, aReply>>
  /\ UNCHANGED <<given, regiven>>

Output(src) ==
  /\ src \in aInputs /\ ~aAsk /\ ~(aKind = "nessa" /\ src = aTurn)
  /\ Emit([k |-> "output", id |-> src, v |-> "text"])
  /\ UNCHANGED <<st, join, turn, cur, steer, steered, owed, nAsk, ran, leaked, folded>>
  /\ UNCHANGED adapterVars
  /\ UNCHANGED <<given, regiven>>

Finish ==
  /\ aTurn # 0 /\ ~aAsk
  /\ Vendor = "claude" /\ ~aCancelled => aLater = {}
  /\ IF aKind = "nessa"
       THEN Emit([k |-> "resp", id |-> aTurn, v |-> IF aCancelled THEN "cancelled" ELSE "end"])
       ELSE UNCHANGED out
  /\ ran' = IF aCancelled \/ aKind # "nessa" THEN ran ELSE ran \cup aInputs
  /\ IF aLater # {}
       THEN \E l \in aLater : aTurn' = l /\ aKind' = "orphan" /\ aInputs' = {l} /\ aLater' = aLater \ {l}
       ELSE aTurn' = 0 /\ aKind' = "none" /\ aInputs' = {} /\ UNCHANGED aLater
  /\ aCancelled' = FALSE
  /\ UNCHANGED <<st, join, turn, cur, steer, steered, owed, nAsk, leaked, folded, aAsk, aReply>>
  /\ UNCHANGED <<given, regiven>>

LaterJoins ==
  /\ Vendor = "claude" /\ aLater # {} /\ ~aAsk /\ ~aCancelled /\ aKind = "nessa"
  /\ aInputs' = aInputs \cup aLater /\ aLater' = {}
  /\ UNCHANGED <<st, join, turn, cur, steer, steered, owed, nAsk, out, ran, leaked, folded,
                 aAsk, aTurn, aKind, aCancelled, aReply>>
  /\ UNCHANGED <<given, regiven>>

MayOutliveCancel == steer # 0 \/ (Vendor = "claude" /\ steered)

Stop ==
  /\ turn = "Running" \/ (turn = "Idle" /\ steer # 0 /\ st[steer] = "SteerSent")
  /\ nAsk' = FALSE
  /\ IF MayOutliveCancel
       THEN /\ turn' = "Idle" /\ cur' = 0 /\ steer' = 0 /\ steered' = FALSE
            /\ st' = [m \in Msgs |-> IF (m = cur \/ join[m] = cur) /\ cur # 0 /\ st[m] \in {"Prompted", "Injected", "Held", "SteerSent"}
                                        THEN "Cancelled"
                                        ELSE IF m = steer THEN "Cancelled" ELSE st[m]]
            /\ aAsk' = FALSE /\ aTurn' = 0 /\ aKind' = "none" /\ aInputs' = {} /\ aCancelled' = FALSE
            /\ aLater' = {} /\ aReply' = <<>> /\ out' = << >>
            /\ UNCHANGED <<join, owed, ran, leaked, folded>>
       ELSE /\ turn' = "Stopping"
            /\ aCancelled' = (aTurn # 0 /\ aKind # "orphan")
            /\ st' = [m \in Msgs |-> IF join[m] = cur /\ st[m] = "Held" THEN "Cancelled" ELSE st[m]]
            /\ UNCHANGED <<join, cur, steer, steered, owed, out, ran, leaked, folded,
                           aAsk, aTurn, aKind, aInputs, aLater, aReply>>
  /\ UNCHANGED <<given, regiven>>

SteerTimeout ==
  /\ steer # 0
  /\ st' = [st EXCEPT ![steer] = IF @ = "Cancelled" THEN @ ELSE "Failed"]
  /\ steer' = 0 /\ owed' = TRUE
  /\ UNCHANGED <<join, turn, cur, steered, nAsk, out, ran, leaked, folded>>
  /\ UNCHANGED adapterVars
  /\ UNCHANGED <<given, regiven>>

Settle(t, how) ==
  [m \in Msgs |-> IF (m = t \/ join[m] = t) /\ st[m] \in {"Prompted", "Injected"} THEN how
                  ELSE IF join[m] = t /\ st[m] = "Held" THEN "Queued"
                  ELSE st[m]]

StopUnanswered ==
  /\ turn = "Stopping"
  /\ st' = Settle(cur, "Cancelled") /\ turn' = "Idle" /\ cur' = 0
  /\ nAsk' = FALSE /\ steered' = FALSE /\ owed' = FALSE
  /\ aAsk' = FALSE /\ aTurn' = 0 /\ aKind' = "none" /\ aInputs' = {} /\ aCancelled' = FALSE
  /\ aLater' = {} /\ aReply' = <<>> /\ out' = <<>>
  /\ UNCHANGED <<join, steer, ran, leaked, folded>>
  /\ UNCHANGED <<given, regiven>>

ReadOutput(r) ==
  /\ leaked' = (leaked \/ (turn = "Running" /\ r.id # cur /\ join[r.id] # cur))
  /\ UNCHANGED <<st, join, turn, cur, steer, steered, owed, nAsk>>
ReadAsk(r) ==
  /\ nAsk' = (turn = "Running" /\ r.id = cur)
  /\ UNCHANGED <<st, join, turn, cur, steer, steered, owed, leaked>>
ReadResp(r) ==
  /\ turn' = "Idle" /\ cur' = 0
  /\ st' = Settle(cur, IF r.v = "end" /\ turn = "Running" THEN "Answered" ELSE "Cancelled")
  /\ nAsk' = FALSE
  /\ UNCHANGED <<join, steer, steered, owed, leaked>>
ReadReply(r) ==
  /\ IF r.id # steer
       THEN UNCHANGED <<st, join, steer, owed>>
       ELSE
         /\ steer' = 0
         /\ LET s == steer
                live == turn = "Running" /\ cur = join[s] /\ st[s] = "SteerSent" IN
            IF st[s] = "Cancelled" THEN UNCHANGED <<st, join, owed>>
            ELSE CASE r.v = "injected" /\ live ->
                        st' = [st EXCEPT ![s] = "Injected"] /\ UNCHANGED <<join, owed>>
                   [] r.v = "promptRequired" ->
                        st' = [st EXCEPT ![s] = "Queued"] /\ join' = [join EXCEPT ![s] = 0] /\ UNCHANGED owed
                   [] OTHER ->
                        st' = [st EXCEPT ![s] = "Failed"] /\ join' = [join EXCEPT ![s] = 0] /\ owed' = TRUE
  /\ UNCHANGED <<turn, cur, steered, nAsk, leaked>>

Read ==
  /\ out # << >> /\ out' = Tail(out)
  /\ LET r == Head(out) IN
       CASE r.k = "output" -> ReadOutput(r)
         [] r.k = "ask" -> ReadAsk(r)
         [] r.k = "resp" -> ReadResp(r)
         [] r.k = "reply" -> ReadReply(r)
  /\ UNCHANGED <<ran, folded>> /\ UNCHANGED adapterVars
  /\ UNCHANGED <<given, regiven>>

Restart ==
  /\ owed /\ turn = "Idle" /\ steer = 0
  /\ owed' = FALSE /\ nAsk' = FALSE /\ steered' = FALSE
  /\ aAsk' = FALSE /\ aTurn' = 0 /\ aKind' = "none" /\ aInputs' = {} /\ aCancelled' = FALSE
  /\ aLater' = {} /\ aReply' = <<>> /\ out' = << >>
  /\ UNCHANGED <<st, join, turn, cur, steer, ran, leaked, folded>>
  /\ UNCHANGED <<given, regiven>>

Next ==
  /\ ~folded /\ ~leaked
  /\ \/ \E m \in Msgs : Type(m) \/ Dispatch(m) \/ SendSteer(m) \/ Output(m)
     \/ TakeSteer \/ Reply \/ AdapterAsk \/ Answer \/ TakeAnswer \/ Finish \/ LaterJoins
     \/ Stop \/ StopUnanswered \/ SteerTimeout \/ Read \/ Restart
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ st \in [Msgs -> States] /\ join \in [Msgs -> 0..N]
  /\ turn \in {"Idle", "Running", "Stopping"} /\ cur \in 0..N /\ steer \in 0..N
NoFold == ~folded
NoLeak == ~leaked
NoRegive == ~regiven
CancelledNeverRuns ==
  \A m \in Msgs : st[m] = "Cancelled" => (m \notin aInputs \cup aLater \/ (aCancelled /\ aKind = "nessa"))
AnsweredRan == \A m \in Msgs : st[m] = "Answered" => m \in ran
NothingStranded ==
  (turn = "Idle" /\ steer = 0 /\ ~owed) => \A m \in Msgs : st[m] \in Ended \cup {"Unsent", "Queued"}
OneSteerAtATime == Cardinality({m \in Msgs : st[m] = "SteerSent"}) <= 1
=============================================================================
