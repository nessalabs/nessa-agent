---- MODULE IssueLeadBrief ----
\* How a new lead thread hears its issue: every lead assignment is owed one
\* brief, sent to the lead's conversation as a turn so the thread starts
\* work, at most once, and only while that assignment still leads.
\*
\* Two owners, one fact each:
\*  - the issues store owns which assignment leads and whether its brief is
\*    owed, sent or dropped (one row per assignment, written in the
\*    transaction that opens the assignment, dropped in the one that ends it);
\*  - the conversation's command store owns whether the brief's turn was
\*    taken, keyed by a request id named by the assignment.
\* The relay carries the row to the conversation and its answer back.
EXTENDS Naturals, FiniteSets, TLC
CONSTANT Threads
VARIABLES open, asgOf, nextAsg, brief, turns, live, inflight, answer, faults, goneSeen
vars == <<open, asgOf, nextAsg, brief, turns, live, inflight, answer, faults, goneSeen>>

None == "none"
MaxAsg == 2
\* Crashes and busy answers, bounded so the relay gets through in the end.
MaxFaults == 1
Asgs == 1..MaxAsg
BriefStates == {"none", "owed", "sent", "dropped"}
Answers == {"none", "taken", "gone", "later"}

Init ==
    /\ open = 0
    /\ asgOf = [a \in Asgs |-> None]
    /\ nextAsg = 1
    /\ brief = [a \in Asgs |-> "none"]
    /\ turns = [a \in Asgs |-> 0]
    /\ live = [t \in Threads |-> TRUE]
    /\ inflight = 0
    /\ answer = "none"
    /\ faults = 0
    /\ goneSeen = {}

\* The transaction that ends assignment `old` drops its brief if unsent.
Drop(b, old) ==
    IF old # 0 /\ b[old] = "owed" THEN [b EXCEPT ![old] = "dropped"] ELSE b

\* The person hands the lead to a thread (a new one started for the issue,
\* or one already there): a new assignment opens and is owed its brief in
\* the same transaction; the old lead's assignment ends.
HandTo(t) ==
    /\ live[t] /\ nextAsg <= MaxAsg
    /\ IF open = 0 THEN TRUE ELSE asgOf[open] # t
    /\ open' = nextAsg
    /\ asgOf' = [asgOf EXCEPT ![nextAsg] = t]
    /\ nextAsg' = nextAsg + 1
    /\ brief' = [Drop(brief, open) EXCEPT ![nextAsg] = "owed"]
    /\ UNCHANGED <<turns, live, inflight, answer, faults, goneSeen>>

\* The person takes the lead back or closes the issue.
EndLead ==
    /\ open # 0
    /\ open' = 0
    /\ brief' = Drop(brief, open)
    /\ UNCHANGED <<asgOf, nextAsg, turns, live, inflight, answer, faults, goneSeen>>

\* A thread's conversation is deleted. One deletion is enough to show
\* every path; a second only grows the state space.
Delete(t) ==
    /\ \A u \in Threads : live[u]
    /\ live' = [live EXCEPT ![t] = FALSE]
    /\ UNCHANGED <<open, asgOf, nextAsg, brief, turns, inflight, answer, faults, goneSeen>>

\* The relay reads a due brief still owed.
Pick(a) ==
    /\ inflight = 0 /\ brief[a] = "owed"
    /\ inflight' = a
    /\ answer' = "none"
    /\ UNCHANGED <<open, asgOf, nextAsg, brief, turns, live, faults, goneSeen>>

\* The relay submits the brief under the assignment's request id. A request
\* already taken answers from its record and queues no second turn. Between
\* Pick and Submit the assignment may have ended: the conversation then takes
\* a brief for a thread that no longer leads, which only tells it the issue.
Submit ==
    /\ inflight # 0 /\ answer = "none"
    /\ LET a == inflight IN
       IF ~live[asgOf[a]]
       THEN /\ answer' = "gone" /\ UNCHANGED <<turns, faults>>
       ELSE \/ /\ answer' = "taken"
               /\ turns' = [turns EXCEPT ![a] = IF @ = 0 THEN 1 ELSE @]
               /\ UNCHANGED faults
            \/ /\ answer' = "later" /\ UNCHANGED turns
               /\ faults < MaxFaults /\ faults' = faults + 1
    /\ UNCHANGED <<open, asgOf, nextAsg, brief, live, inflight, goneSeen>>

\* Taken: the row moves on only while still owed. Later: it stays owed.
Settle ==
    /\ inflight # 0 /\ answer \in {"taken", "later"}
    /\ LET a == inflight IN
       brief' = IF answer = "taken" /\ brief[a] = "owed"
                THEN [brief EXCEPT ![a] = "sent"] ELSE brief
    /\ inflight' = 0
    /\ answer' = "none"
    /\ UNCHANGED <<open, asgOf, nextAsg, turns, live, faults, goneSeen>>

\* Gone: the relay ends the lead if this assignment still leads; ending it
\* drops the brief in the same transaction. A refused end leaves it owed.
EndDead ==
    /\ inflight # 0 /\ answer = "gone"
    /\ LET a == inflight IN
       /\ open' = IF open = a THEN 0 ELSE open
       /\ brief' = IF open = a THEN Drop(brief, a) ELSE brief
       /\ goneSeen' = goneSeen \cup {a}
    /\ inflight' = 0
    /\ answer' = "none"
    /\ UNCHANGED <<asgOf, nextAsg, turns, live, faults>>

\* The gateway stops; the relay forgets what it had in hand.
Crash ==
    /\ inflight # 0 /\ faults < MaxFaults
    /\ inflight' = 0
    /\ answer' = "none"
    /\ faults' = faults + 1
    /\ UNCHANGED <<open, asgOf, nextAsg, brief, turns, live, goneSeen>>

Person == (\E t \in Threads : HandTo(t) \/ Delete(t)) \/ EndLead
Relay == (\E a \in Asgs : Pick(a)) \/ Submit \/ Settle \/ EndDead

Next == Person \/ Relay \/ Crash

Spec == Init /\ [][Next]_vars

Bounded == TRUE

TypeOK ==
    /\ open \in 0..MaxAsg
    /\ asgOf \in [Asgs -> Threads \cup {None}]
    /\ nextAsg \in 1..(MaxAsg + 1)
    /\ brief \in [Asgs -> BriefStates]
    /\ turns \in [Asgs -> 0..2]
    /\ live \in [Threads -> BOOLEAN]
    /\ inflight \in 0..MaxAsg
    /\ answer \in Answers
    /\ faults \in 0..MaxFaults
    /\ goneSeen \subseteq Asgs

\* One assignment, at most one brief turn, however often it was tried.
OneBriefEach == \A a \in Asgs : turns[a] <= 1

\* The store says sent only after the conversation took the turn.
SentMeansTaken == \A a \in Asgs : brief[a] = "sent" => turns[a] >= 1

\* A brief is owed only to the assignment that leads now.
OwedOnlyToTheLead == \A a \in Asgs : brief[a] = "owed" => open = a

\* A lead whose conversation the relay found gone does not stay the lead:
\* the issue does not say Working with nothing that can run.
GoneLeadEnds == \A a \in goneSeen : open # a
====
