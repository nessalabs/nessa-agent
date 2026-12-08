---- MODULE SwarmDelivery ----
EXTENDS Integers, Sequences, FiniteSets, TLC

CONSTANTS Coordinator, Helpers, N

Threads == {Coordinator} \cup Helpers
Ids == 1..N
Kinds == {"queued", "steering", "passive"}

VARIABLES turn, init, queue, next, from, to, kind, state, workOf, repTurn, rep, live,
          owed, awaiting, continued, restarted, held, lastSendInit, lastStart, stops, slipped

vars == <<turn, init, queue, next, from, to, kind, state, workOf, repTurn, rep, live,
          owed, awaiting, continued, restarted, held, lastSendInit, lastStart, stops>>

Init ==
  /\ turn = [t \in Threads |-> IF t = Coordinator THEN "running" ELSE "idle"]
  /\ init = [t \in Threads |-> IF t = Coordinator THEN "owner" ELSE "none"]
  /\ queue = [t \in Threads |-> <<>>]
  /\ next = 1
  /\ from = [i \in Ids |-> Coordinator]
  /\ to = [i \in Ids |-> Coordinator]
  /\ kind = [i \in Ids |-> "queued"]
  /\ state = [i \in Ids |-> "unsent"]
  /\ workOf = [t \in Threads |-> 0]
  /\ repTurn = [t \in Threads |-> 0]
  /\ rep = [i \in Ids |-> "none"]
  /\ live = [i \in Ids |-> 0]
  /\ owed = [i \in Ids |-> FALSE]
  /\ awaiting = [i \in Ids |-> FALSE]
  /\ continued = [t \in Threads |-> FALSE]
  /\ restarted = FALSE
  /\ held = FALSE
  /\ lastSendInit = "owner"
  /\ lastStart = [kind |-> "none", jumped |-> FALSE]
  /\ stops = 0
  /\ slipped = {}

InQueue(t, item) == \E p \in 1..Len(queue[t]) : queue[t][p] = item
Remove(s, p) == SubSeq(s, 1, p - 1) \o SubSeq(s, p + 1, Len(s))
RemoveAll(s, S) == SelectSeq(s, LAMBDA x : ~(x[1] = "m" /\ x[2] \in S))

Send(f, t, k) ==
  /\ next <= N /\ f # t
  /\ turn[f] = "running" /\ init[f] = "owner"
  /\ next' = next + 1
  /\ from' = [from EXCEPT ![next] = f]
  /\ to' = [to EXCEPT ![next] = t]
  /\ kind' = [kind EXCEPT ![next] = k]
  /\ lastSendInit' = init[f]
  /\ IF k = "passive"
     THEN /\ state' = [state EXCEPT ![next] = "noted"]
          /\ UNCHANGED queue
     ELSE /\ state' = [state EXCEPT ![next] = "queued"]
          /\ queue' = [queue EXCEPT ![t] = Append(@, <<"m", next>>)]
  /\ UNCHANGED <<stops, turn, init, workOf, repTurn, rep, live, owed, awaiting, continued, restarted, held, lastStart>>

Pick(t) == 1

Dequeue(t) ==
  /\ turn[t] \in {"idle", "closed"} /\ ~continued[t] /\ queue[t] # <<>>
  /\ LET p == Pick(t) IN LET item == queue[t][p] IN LET i == item[2] IN
     /\ item[1] = "r" => ~held
     /\ queue' = [queue EXCEPT ![t] = Remove(@, p)]
     /\ turn' = [turn EXCEPT ![t] = "running"]
     /\ init' = [init EXCEPT ![t] = "agent"]
     /\ IF item[1] = "m"
        THEN /\ state' = [state EXCEPT ![i] = "delivered"]
             /\ workOf' = [workOf EXCEPT ![t] = i]
             /\ lastStart' = [kind |-> kind[i],
                              jumped |-> \E j \in 1..(i - 1) : from[j] = from[i] /\ to[j] = to[i] /\ state[j] = "queued"]
             /\ UNCHANGED <<rep, live, repTurn>>
        ELSE /\ rep' = [rep EXCEPT ![i] = "delivering"]
             /\ live' = [live EXCEPT ![i] = @ + 1]
             /\ repTurn' = [repTurn EXCEPT ![t] = i]
             /\ lastStart' = [kind |-> "report", jumped |-> FALSE]
             /\ UNCHANGED <<state, workOf>>
  /\ UNCHANGED <<stops, next, from, to, kind, owed, awaiting, continued, restarted, held, lastSendInit>>

Await(i) ==
  /\ state[i] \in {"queued", "delivered"} /\ ~awaiting[i] /\ rep[i] = "none"
  /\ turn[from[i]] = "running" /\ init[from[i]] = "owner"
  /\ awaiting' = [awaiting EXCEPT ![i] = TRUE]
  /\ UNCHANGED <<stops, turn, init, queue, next, from, to, kind, state, workOf, repTurn, rep, live, owed, continued, restarted, held, lastSendInit, lastStart>>

AwaitTimesOut(i) ==
  /\ awaiting[i]
  /\ awaiting' = [awaiting EXCEPT ![i] = FALSE]
  /\ UNCHANGED <<stops, turn, init, queue, next, from, to, kind, state, workOf, repTurn, rep, live, owed, continued, restarted, held, lastSendInit, lastStart>>

Release(t) == [i \in Ids |-> IF from[i] = t THEN FALSE ELSE awaiting[i]]

End(t) ==
  /\ turn[t] = "running"
  /\ turn' = [turn EXCEPT ![t] = "idle"]
  /\ workOf' = [workOf EXCEPT ![t] = 0]
  /\ repTurn' = [repTurn EXCEPT ![t] = 0]
  /\ owed' = IF workOf[t] # 0 THEN [owed EXCEPT ![workOf[t]] = TRUE] ELSE owed
  /\ rep' = IF repTurn[t] # 0 THEN [rep EXCEPT ![repTurn[t]] = "delivered"] ELSE rep
  /\ awaiting' = Release(t)
  /\ UNCHANGED <<stops, init, queue, next, from, to, kind, state, live, continued, restarted, held, lastSendInit, lastStart>>

WriteReport(i) ==
  /\ owed[i] /\ rep[i] = "none"
  /\ \E cut \in BOOLEAN :
     IF awaiting[i] /\ ~cut /\ turn[from[i]] = "running"
     THEN /\ rep' = [rep EXCEPT ![i] = "claimed"]
          /\ live' = [live EXCEPT ![i] = @ + 1]
          /\ UNCHANGED queue
     ELSE /\ rep' = [rep EXCEPT ![i] = "queued"]
          /\ queue' = [queue EXCEPT ![from[i]] = Append(@, <<"r", i>>)]
          /\ UNCHANGED live
  /\ UNCHANGED <<stops, turn, init, next, from, to, kind, state, workOf, repTurn, owed, awaiting, continued, restarted, held, lastSendInit, lastStart>>

AckReport(i) ==
  /\ owed[i] /\ rep[i] # "none"
  /\ owed' = [owed EXCEPT ![i] = FALSE]
  /\ UNCHANGED <<stops, turn, init, queue, next, from, to, kind, state, workOf, repTurn, rep, live, awaiting, continued, restarted, held, lastSendInit, lastStart>>

Requeue(i) == [queue EXCEPT ![from[i]] = Append(@, <<"r", i>>)]

PersonStop(t) ==
  /\ turn[t] = "running" /\ stops < 1
  /\ stops' = stops + 1
  /\ turn' = [turn EXCEPT ![t] = "idle"]
  /\ workOf' = [workOf EXCEPT ![t] = 0]
  /\ repTurn' = [repTurn EXCEPT ![t] = 0]
  /\ owed' = IF workOf[t] # 0 THEN [owed EXCEPT ![workOf[t]] = TRUE] ELSE owed
  /\ awaiting' = Release(t)
  /\ IF repTurn[t] # 0
     THEN /\ rep' = [rep EXCEPT ![repTurn[t]] = "queued"]
          /\ live' = [live EXCEPT ![repTurn[t]] = @ - 1]
          /\ queue' = Requeue(repTurn[t])
          /\ held' = TRUE
     ELSE UNCHANGED <<rep, live, queue, held>>
  /\ UNCHANGED <<init, next, from, to, kind, state, continued, restarted, lastSendInit, lastStart>>

PersonInput ==
  /\ held
  /\ held' = FALSE
  /\ UNCHANGED <<stops, turn, init, queue, next, from, to, kind, state, workOf, repTurn, rep, live, owed, awaiting, continued, restarted, lastSendInit, lastStart>>

CancelQueued(i) ==
  /\ state[i] = "queued"
  /\ \E p \in 1..Len(queue[to[i]]) :
       /\ queue[to[i]][p] = <<"m", i>>
       /\ state' = [state EXCEPT ![i] = "cancelled"]
       /\ owed' = [owed EXCEPT ![i] = TRUE]
       /\ queue' = [queue EXCEPT ![to[i]] = Remove(@, p)]
  /\ UNCHANGED <<stops, turn, init, next, from, to, kind, workOf, repTurn, rep, live, awaiting, continued, restarted, held, lastSendInit, lastStart>>

OwnerClose(t) ==
  /\ t \in Helpers /\ turn[t] = "idle" /\ ~continued[t]
  /\ LET gone == {i \in Ids : state[i] = "queued" /\ to[i] = t} IN
     /\ turn' = [turn EXCEPT ![t] = "closed"]
     /\ state' = [i \in Ids |-> IF i \in gone THEN "cancelled" ELSE state[i]]
     /\ owed' = [i \in Ids |-> owed[i] \/ i \in gone]
     /\ queue' = [queue EXCEPT ![t] = RemoveAll(@, gone)]
  /\ UNCHANGED <<stops, init, next, from, to, kind, workOf, repTurn, rep, live, awaiting, continued, restarted, held, lastSendInit, lastStart>>

Restart ==
  /\ ~restarted
  /\ \E keep \in SUBSET {t \in Threads : turn[t] = "running"} :
     LET lost == {t \in Threads : turn[t] = "running"} \ keep
         redo == {repTurn[t] : t \in lost} \ {0} IN
     /\ restarted' = TRUE
     /\ continued' = [t \in Threads |-> t \in keep]
     /\ turn' = [t \in Threads |-> IF turn[t] = "running" THEN "idle" ELSE turn[t]]
     /\ owed' = [i \in Ids |-> owed[i] \/ \E t \in lost : workOf[t] = i]
     /\ workOf' = [t \in Threads |-> IF t \in lost THEN 0 ELSE workOf[t]]
     /\ repTurn' = [t \in Threads |-> IF t \in lost THEN 0 ELSE repTurn[t]]
     /\ rep' = [i \in Ids |-> IF i \in redo THEN "queued" ELSE rep[i]]
     /\ live' = [i \in Ids |-> IF i \in redo THEN live[i] - 1 ELSE live[i]]
     /\ queue' = [t \in Threads |-> queue[t] \o
                    IF t = Coordinator THEN [k \in 1..Cardinality(redo) |-> <<"r", CHOOSE i \in redo : TRUE>>] ELSE <<>>]
     /\ awaiting' = [i \in Ids |-> FALSE]
  /\ UNCHANGED <<stops, init, next, from, to, kind, state, held, lastSendInit, lastStart>>

Resume(t) ==
  /\ continued[t]
  /\ continued' = [continued EXCEPT ![t] = FALSE]
  /\ turn' = [turn EXCEPT ![t] = "running"]
  /\ lastStart' = [kind |-> "resumed", jumped |-> FALSE]
  /\ UNCHANGED <<stops, init, queue, next, from, to, kind, state, workOf, repTurn, rep, live, owed, awaiting, restarted, held, lastSendInit>>

Step ==
  \/ \E f, t \in Threads, k \in Kinds : Send(f, t, k)
  \/ \E t \in Threads : Dequeue(t) \/ End(t) \/ Resume(t) \/ OwnerClose(t) \/ PersonStop(t)
  \/ \E i \in Ids : Await(i) \/ AwaitTimesOut(i) \/ CancelQueued(i) \/ WriteReport(i) \/ AckReport(i)
  \/ Restart \/ PersonInput

Fairness == /\ \A t \in Threads : WF_vars(Dequeue(t)) /\ WF_vars(End(t)) /\ WF_vars(Resume(t))
            /\ \A i \in Ids : WF_vars(WriteReport(i)) /\ WF_vars(AckReport(i))
            /\ WF_vars(PersonInput)

Settle ==
  \/ \E t \in Threads : Dequeue(t) \/ End(t) \/ Resume(t)
  \/ \E i \in Ids : WriteReport(i) \/ AckReport(i)
  \/ PersonInput

ClaimedOnlyByAWaitingCallStep ==
  \A i \in Ids : (rep'[i] = "claimed" /\ rep[i] # "claimed")
        => awaiting[i] /\ turn[from[i]] = "running" /\ init[from[i]] = "owner"

Slips == IF ClaimedOnlyByAWaitingCallStep THEN {} ELSE {"ClaimedOnlyByAWaitingCall"}

Next == Step /\ slipped' = slipped \cup Slips

Spec == Init /\ [][Next]_<<vars, slipped>> /\ Fairness

TypeOK == state \in [Ids -> {"unsent", "queued", "delivered", "noted", "cancelled"}]
NoLostMessage == \A i \in Ids : state[i] = "queued" <=> InQueue(to[i], <<"m", i>>)
NoLostReport == \A i \in Ids : rep[i] = "queued" <=> InQueue(from[i], <<"r", i>>)
AtMostOneLiveDelivery == \A i \in Ids : live[i] <= 1
FifoPerPair == ~lastStart.jumped
PassiveNeverStartsATurn == lastStart.kind # "passive"
OnlyOwnerTurnsSend == lastSendInit = "owner"
ClaimedOnlyByAWaitingCall == "ClaimedOnlyByAWaitingCall" \notin slipped
Quiet == /\ \A t \in Threads : turn[t] # "running" /\ queue[t] = <<>> /\ ~continued[t]
         /\ \A i \in Ids : ~owed[i]
NoDeadEnd == ~Quiet => ENABLED Settle
EveryQueuedMessageSettles == \A i \in Ids : state[i] = "queued" ~> state[i] \in {"delivered", "cancelled"}
EveryWorkIsReported == \A i \in Ids : state[i] \in {"delivered", "cancelled"} ~> rep[i] \in {"delivered", "claimed"}
SwarmQuiesces == <>[]Quiet

Unbroken ==
  /\ slipped = {}
  /\ NoLostMessage /\ NoLostReport /\ AtMostOneLiveDelivery
  /\ FifoPerPair /\ PassiveNeverStartsATurn /\ OnlyOwnerTurnsSend

ControlScope ==
  /\ Unbroken
  /\ TLCGet("level") <= 12
  /\ \A t \in Threads : Len(queue[t]) <= N
  /\ \A i \in Ids : kind[i] # "steering"
  /\ next <= 2 \/ (/\ \A i \in Ids : kind[i] = "queued" /\ state[i] # "cancelled"
                   /\ ~restarted /\ stops = 0 /\ ~awaiting[2])
====
