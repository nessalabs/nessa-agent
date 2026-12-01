---- MODULE IssueLeadBrief ----
\* How a new lead thread hears its issue: every lead assignment is owed one
\* brief, sent to the lead's conversation as a turn so the thread starts
\* work, at most once, and only while that assignment still leads.
\*
\* Two owners, one fact each:
\*  - the issues store owns which assignment leads and whether its brief is
\*    owed, sent or dropped (one row per assignment, written in the
\*    transaction that opens the assignment, dropped in the one that ends it);
\*  - the conversation owns whether the brief's turn is on record, and its
\*    command store owns each request's answer, keyed by a request id named
\*    by the assignment and the brief's generation.
\* A request that settled or was cut off without a turn is spent: it answers
\* the same forever. Only the conversation's record says whether a turn is
\* there, so the relay reads it before it marks the brief sent or moves the
\* brief to a new request.
\* The relay carries the row to the conversation and its answer back.
EXTENDS Naturals, FiniteSets, TLC
CONSTANT Threads
VARIABLES open, asgOf, nextAsg, brief, gen, req, rec, live, inflight, answer, faults, goneSeen
vars == <<open, asgOf, nextAsg, brief, gen, req, rec, live, inflight, answer, faults, goneSeen>>

None == "none"
MaxAsg == 2
MaxGen == 1
\* Busy answers and spent requests, bounded so the relay gets
\* through in the end.
MaxFaults == 1
Asgs == 1..MaxAsg
Gens == 0..MaxGen
BriefStates == {"none", "owed", "sent", "dropped"}
ReqStates == {"new", "taken", "spent"}
Answers == {"none", "taken", "gone", "later", "spent"}

Init ==
    /\ open = 0
    /\ asgOf = [a \in Asgs |-> None]
    /\ nextAsg = 1
    /\ brief = [a \in Asgs |-> "none"]
    /\ gen = [a \in Asgs |-> 0]
    /\ req = [a \in Asgs |-> [g \in Gens |-> "new"]]
    /\ rec = [a \in Asgs |-> [g \in Gens |-> FALSE]]
    /\ live = [t \in Threads |-> TRUE]
    /\ inflight = 0
    /\ answer = "none"
    /\ faults = 0
    /\ goneSeen = {}

\* The transaction that ends assignment `old` drops its brief if unsent.
Drop(b, old) ==
    IF old # 0 /\ b[old] = "owed" THEN [b EXCEPT ![old] = "dropped"] ELSE b

Taken(a) == \E g \in Gens : rec[a][g]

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
    /\ UNCHANGED <<gen, req, rec, live, inflight, answer, faults, goneSeen>>

\* The person takes the lead back or closes the issue. Ending a lead while the
\* relay holds its brief is the same race as handing it on, which HandTo
\* already takes mid-send, so this step waits for the relay to be idle.
EndLead ==
    /\ open # 0 /\ inflight = 0
    /\ open' = 0
    /\ brief' = Drop(brief, open)
    /\ UNCHANGED <<asgOf, nextAsg, gen, req, rec, live, inflight, answer, faults, goneSeen>>

\* The lead's conversation is deleted while the relay is between briefs. One
\* deletion is enough to show every path; deleting a thread that does not
\* lead, or deleting it mid-send, reaches the same states and only grows the
\* state space.
Delete(t) ==
    /\ \A u \in Threads : live[u]
    /\ inflight = 0 /\ open # 0 /\ asgOf[open] = t
    /\ live' = [live EXCEPT ![t] = FALSE]
    /\ UNCHANGED <<open, asgOf, nextAsg, brief, gen, req, rec, inflight, answer, faults, goneSeen>>

\* The relay reads a due brief still owed.
Pick(a) ==
    /\ inflight = 0 /\ brief[a] = "owed"
    /\ inflight' = a
    /\ answer' = "none"
    /\ UNCHANGED <<open, asgOf, nextAsg, brief, gen, req, rec, live, faults, goneSeen>>

\* The relay submits the brief under the request named by the assignment and
\* its generation. A request already answered answers the same again. A new
\* one is taken; or is busy before anything is saved; or is spent with its
\* turn on record (the gateway stopped after the save, before the answer);
\* or is spent with no turn (the gateway stopped, or the effect failed,
\* after the attempt was saved). A relay that stops with the brief in hand
\* only reads it again, which is the busy path.
Submit ==
    /\ inflight # 0 /\ answer = "none"
    /\ LET a == inflight
           g == gen[a]
       IN
       IF ~live[asgOf[a]]
       THEN /\ answer' = "gone" /\ UNCHANGED <<req, rec, faults>>
       ELSE IF req[a][g] = "taken" THEN /\ answer' = "taken" /\ UNCHANGED <<req, rec, faults>>
       ELSE IF req[a][g] = "spent" THEN /\ answer' = "spent" /\ UNCHANGED <<req, rec, faults>>
       ELSE \/ /\ answer' = "taken"
               /\ req' = [req EXCEPT ![a][g] = "taken"]
               /\ rec' = [rec EXCEPT ![a][g] = TRUE]
               /\ UNCHANGED faults
            \/ /\ answer' = "later" /\ UNCHANGED <<req, rec>>
               /\ faults < MaxFaults /\ faults' = faults + 1
            \/ /\ answer' = "spent"
               /\ req' = [req EXCEPT ![a][g] = "spent"]
               /\ rec' = [rec EXCEPT ![a][g] = TRUE]
               /\ faults < MaxFaults /\ faults' = faults + 1
            \/ /\ answer' = "spent"
               /\ req' = [req EXCEPT ![a][g] = "spent"]
               /\ UNCHANGED rec
               /\ faults < MaxFaults /\ faults' = faults + 1
    /\ UNCHANGED <<open, asgOf, nextAsg, brief, gen, live, inflight, goneSeen>>

\* Taken: the row moves on only while still owed. Later: it stays owed.
\* Spent: the conversation's record decides. A turn on record marks it sent;
\* none moves the owed brief to its next request.
Settle ==
    /\ inflight # 0 /\ answer \in {"taken", "later", "spent"}
    /\ LET a == inflight
           g == gen[a]
       IN
       /\ brief' = IF brief[a] = "owed" /\ (answer = "taken" \/ (answer = "spent" /\ rec[a][g]))
                   THEN [brief EXCEPT ![a] = "sent"] ELSE brief
       /\ gen' = IF brief[a] = "owed" /\ answer = "spent" /\ ~rec[a][g] /\ g < MaxGen
                 THEN [gen EXCEPT ![a] = g + 1] ELSE gen
    /\ inflight' = 0
    /\ answer' = "none"
    /\ UNCHANGED <<open, asgOf, nextAsg, req, rec, live, faults, goneSeen>>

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
    /\ UNCHANGED <<asgOf, nextAsg, gen, req, rec, live, faults>>

Person == (\E t \in Threads : HandTo(t) \/ Delete(t)) \/ EndLead
Relay == (\E a \in Asgs : Pick(a)) \/ Submit \/ Settle \/ EndDead

Next == Person \/ Relay

Spec == Init /\ [][Next]_vars

Bounded == TRUE

TypeOK ==
    /\ open \in 0..MaxAsg
    /\ asgOf \in [Asgs -> Threads \cup {None}]
    /\ nextAsg \in 1..(MaxAsg + 1)
    /\ brief \in [Asgs -> BriefStates]
    /\ gen \in [Asgs -> Gens]
    /\ req \in [Asgs -> [Gens -> ReqStates]]
    /\ rec \in [Asgs -> [Gens -> BOOLEAN]]
    /\ live \in [Threads -> BOOLEAN]
    /\ inflight \in 0..MaxAsg
    /\ answer \in Answers
    /\ faults \in 0..MaxFaults
    /\ goneSeen \subseteq Asgs

\* One assignment, at most one brief turn, however often it was tried.
OneBriefEach == \A a \in Asgs : Cardinality({g \in Gens : rec[a][g]}) <= 1

\* The store says sent only when the conversation has the turn on record.
SentMeansTaken == \A a \in Asgs : brief[a] = "sent" => Taken(a)

\* A brief is owed only to the assignment that leads now.
OwedOnlyToTheLead == \A a \in Asgs : brief[a] = "owed" => open = a

\* A lead whose conversation the relay found gone does not stay the lead:
\* the issue does not say Working with nothing that can run.
GoneLeadEnds == \A a \in goneSeen : open # a
====
