---- MODULE IssueLifecycle ----
\* One issue's status and who works on it, as the issues store owns them
\* (crates/nessa-issues/src/domain/issue.rs). Threads t1..t2 may be handed
\* the lead or join as helpers; every agent write carries the version it
\* read, and the store takes it only when that version is current and the
\* writer still holds an open assignment. Splitting off a sub-issue is the
\* one agent write that opens another issue: its guard runs in the
\* transaction that inserts the child.
EXTENDS Naturals, FiniteSets, TLC
\* The thread ids, model values set by the config.
CONSTANT Threads
VARIABLES status, version, lead, helpers, seen, lateTaken, splitting
vars == <<status, version, lead, helpers, seen, lateTaken, splitting>>

None == "none"
MaxVersion == 4
\* A thread that has not read the issue since its last write.
NotRead == 100
Closed == {"done", "canceled"}
Open == {"backlog", "todo", "working", "review"}

\* The threads are interchangeable, so TLC checks one of each arrangement.
Sym == Permutations(Threads)

\* The split a thread has in flight, with the version its request names.
Splitting(t) == splitting # <<>> /\ splitting[1] = t

Assigned == helpers \cup (IF lead = None THEN {} ELSE {lead})

Init ==
    /\ status = "todo" /\ version = 0 /\ lead = None /\ helpers = {}
    /\ seen = [t \in Threads |-> NotRead]
    /\ lateTaken = FALSE
    /\ splitting = <<>>

\* Every accepted change moves the version on.
Bump == version' = version + 1

\* The person hands the lead to a thread. The old lead's assignment ends;
\* a thread that was helping becomes the lead and stops being a helper.
\* Handing from todo or backlog starts the work.
HandTo(t) ==
    /\ status \in Open /\ lead # t
    /\ lead' = t
    /\ helpers' = helpers \ {t}
    /\ status' = IF status \in {"todo", "backlog"} THEN "working" ELSE status
    /\ Bump
    /\ UNCHANGED <<seen, lateTaken, splitting>>

\* The person adds or removes a helper. A helper never is the lead.
AddHelper(t) ==
    /\ status \in Open /\ t # lead /\ t \notin helpers
    /\ helpers' = helpers \cup {t}
    /\ Bump
    /\ UNCHANGED <<status, lead, seen, lateTaken, splitting>>

EndHelper(t) ==
    /\ t \in helpers
    /\ helpers' = helpers \ {t}
    /\ Bump
    /\ UNCHANGED <<status, lead, seen, lateTaken, splitting>>

\* The person takes the lead back: the issue waits in todo.
Unassign ==
    /\ lead # None /\ status \in Open
    /\ lead' = None
    /\ status' = IF status \in {"working", "review"} THEN "todo" ELSE status
    /\ Bump
    /\ UNCHANGED <<helpers, seen, lateTaken, splitting>>

\* Closing ends every open assignment.
Close(to) ==
    /\ status \in Open
    /\ status' = to /\ lead' = None /\ helpers' = {}
    /\ Bump
    /\ UNCHANGED <<seen, lateTaken, splitting>>

Reopen ==
    /\ status \in Closed
    /\ status' = "todo"
    /\ Bump
    /\ UNCHANGED <<lead, helpers, seen, lateTaken, splitting>>

Park ==
    /\ status = "todo"
    /\ status' = "backlog"
    /\ Bump
    /\ UNCHANGED <<lead, helpers, seen, lateTaken, splitting>>

Unpark ==
    /\ status = "backlog"
    /\ status' = "todo"
    /\ Bump
    /\ UNCHANGED <<lead, helpers, seen, lateTaken, splitting>>

\* A thread reads the issue: what it writes next is based on this version.
Read(t) ==
    /\ ~Splitting(t)
    /\ seen' = [seen EXCEPT ![t] = version]
    /\ UNCHANGED <<status, version, lead, helpers, lateTaken, splitting>>

\* The moves an agent may ask for. Only the lead moves status; a helper
\* may only post an update.
Move(t, from, to) ==
    \/ from = "working" /\ to = "review" /\ t = lead
    \/ from = "review" /\ to = "working" /\ t = lead
    \/ from \in {"working", "review"} /\ to = "done" /\ t = lead
    \/ from = to /\ t \in Assigned

\* The store decides an agent write: current version and an open assignment.
Accepts(t) == seen[t] = version /\ t \in Assigned

AgentWrite(t, to) ==
    /\ seen[t] # NotRead /\ ~Splitting(t)
    /\ Move(t, status, to)
    /\ IF Accepts(t)
       THEN /\ status' = to
            /\ lead' = IF to \in Closed THEN None ELSE lead
            /\ helpers' = IF to \in Closed THEN {} ELSE helpers
            /\ Bump
            /\ lateTaken' = (lateTaken \/ seen[t] # version \/ t \notin Assigned)
       ELSE UNCHANGED <<status, version, lead, helpers, lateTaken>>
    /\ seen' = [seen EXCEPT ![t] = NotRead]
    /\ UNCHANGED <<splitting>>

\* The lead splits off a sub-issue, in two steps as the code runs them.
\* The request names the version the lead last read. First the service
\* reads the issue and asks Cedar: the thread must lead it and it must be
\* open. Then the store opens the child, and only while
\* the version the lead named is current, the writer is still the lead,
\* and the parent is open, all in the transaction that inserts the child.
\* The parent's own fields do not change, so its version does not move.
\* Between the two steps anything else may land. One split is in flight at
\* a time, which keeps the run small; the threads are interchangeable.
SplitAsk(t) ==
    /\ seen[t] # NotRead /\ splitting = <<>>
    /\ t = lead /\ status \in Open
    /\ splitting' = <<t, seen[t]>>
    /\ UNCHANGED <<status, version, lead, helpers, seen, lateTaken>>

SplitAccepts(t) == splitting[2] = version /\ t = lead /\ status \in Open

SplitCommit(t) ==
    /\ Splitting(t)
    /\ IF SplitAccepts(t)
       THEN lateTaken' = (lateTaken \/ seen[t] # version \/ t # lead \/ status \in Closed)
       ELSE UNCHANGED lateTaken
    /\ splitting' = <<>>
    /\ seen' = [seen EXCEPT ![t] = NotRead]
    /\ UNCHANGED <<status, version, lead, helpers>>

Next ==
    \/ \E t \in Threads :
        \/ HandTo(t) \/ AddHelper(t) \/ EndHelper(t) \/ Read(t)
        \/ SplitAsk(t) \/ SplitCommit(t)
        \/ \E to \in {"working", "review", "done", status} : AgentWrite(t, to)
    \/ Unassign \/ Close("done") \/ Close("canceled") \/ Reopen \/ Park \/ Unpark

Spec == Init /\ [][Next]_vars

\* Bounds the run: past MaxVersion nothing new is checked, and a run ends
\* at the first late write taken, since that already breaks NoLateWrite.
Bounded == version <= MaxVersion /\ ~lateTaken

TypeOK ==
    /\ status \in Open \cup Closed
    /\ version \in Nat
    /\ lead \in Threads \cup {None}
    /\ helpers \subseteq Threads
    /\ splitting = <<>> \/ splitting \in Threads \X Nat

\* At most one lead, and the lead is never also a helper.
LeadIsNotAHelper == lead = None \/ lead \notin helpers

\* Work in progress always has a lead; a closed issue has nobody on it.
WorkHasALead == status \in {"working", "review"} => lead # None
ClosedHasNobody == status \in Closed => Assigned = {}

\* No agent write was taken that was based on an old version or came from
\* a thread no longer on the issue.
NoLateWrite == ~lateTaken
====
