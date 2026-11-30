---- MODULE IssueAgentDelivery ----
\* How a person's comment on an issue reaches the issue's lead thread as a
\* next-turn note, and is taken by at most one turn, of a thread that led
\* the issue when that turn was checked.
\*
\* Two owners, one fact each:
\*  - the issues store owns which lead assignment the comment is owed to
\*    (its outbox row) and which assignment is the open lead;
\*  - each thread's conversation owns whether the note is pending, taken by
\*    a turn, or retired. A take and a withdraw are that one writer's.
\* The relay (in the server's composition) carries the row to the
\* conversation and the conversation's answers back to the row.
\*
\* One comment: two comments are two rows and two notes, and share only
\* the conversation's quotas, modelled here as the refused leave.
EXTENDS Naturals, FiniteSets, TLC
CONSTANT Threads
VARIABLES open, asgOf, nextAsg, row, inflight, note, live, turn, seen,
          checkedOpen, takes, badTake, wrongDrop, reowedExpired, tried
vars == <<open, asgOf, nextAsg, row, inflight, note, live, turn, seen,
          checkedOpen, takes, badTake, wrongDrop, reowedExpired, tried>>

None == "none"
MaxAsg == 2
Asgs == 1..MaxAsg
\* owed: to be left in the assignment's thread; left: left there;
\* recall: its assignment ended, to be settled with that conversation;
\* dead: that conversation refused it as deleted; done: a turn took it;
\* ended: it expired there or the conversation is full; dropped: no lead.
RowStates == {"none", "owed", "left", "recall", "dead", "done", "ended", "dropped"}
\* gone: the note's conversation was deleted, and with it every record of
\* whether a turn took the note.
NoteStates == {"absent", "pending", "taken", "withdrawn", "expired", "gone"}

Sym == Permutations(Threads)

Init ==
    /\ open = 0
    /\ asgOf = [a \in Asgs |-> None]
    /\ nextAsg = 1
    /\ row = [st |-> "none", a |-> 0]
    /\ inflight = 0
    /\ note = [a \in Asgs |-> "absent"]
    /\ live = [t \in Threads |-> TRUE]
    /\ turn = [t \in Threads |-> "idle"]
    /\ seen = [t \in Threads |-> {}]
    /\ checkedOpen = [t \in Threads |-> 0]
    /\ takes = 0
    /\ badTake = FALSE
    /\ wrongDrop = FALSE
    /\ reowedExpired = FALSE
    /\ tried = FALSE

LeadThread == IF open = 0 THEN None ELSE asgOf[open]

\* In the transaction that ends assignment `old`, a row owed to it, left
\* under it, or refused for it is recalled.
Recall(old) ==
    IF row.st \in {"owed", "left", "dead"} /\ row.a = old
    THEN [st |-> "recall", a |-> old]
    ELSE row

\* The person hands the lead to a live thread: a new assignment opens.
HandTo(t) ==
    /\ live[t] /\ LeadThread # t /\ nextAsg <= MaxAsg
    /\ open' = nextAsg
    /\ asgOf' = [asgOf EXCEPT ![nextAsg] = t]
    /\ nextAsg' = nextAsg + 1
    /\ row' = Recall(open)
    /\ UNCHANGED <<inflight, note, live, turn, seen, checkedOpen, takes, badTake, wrongDrop, reowedExpired, tried>>

\* The person takes the lead back, or closes the issue. Bounded to after
\* the last hand-off: taking it back and handing it on again is a
\* hand-off with a gap, which the deleted lead's path also covers.
EndLead ==
    /\ open # 0 /\ nextAsg > MaxAsg
    /\ open' = 0
    /\ row' = Recall(open)
    /\ UNCHANGED <<asgOf, nextAsg, inflight, note, live, turn, seen, checkedOpen, takes, badTake, wrongDrop, reowedExpired, tried>>

\* The comment and its outbox row are one transaction, which reads the
\* open lead assignment in that transaction.
Comment ==
    /\ row.st = "none"
    /\ row' = IF open # 0 THEN [st |-> "owed", a |-> open] ELSE [st |-> "dropped", a |-> 0]
    /\ wrongDrop' = (wrongDrop \/ (open # 0 /\ row'.st = "dropped"))
    /\ UNCHANGED <<open, asgOf, nextAsg, inflight, note, live, turn, seen, checkedOpen, takes, badTake, reowedExpired, tried>>

\* The relay reads an owed row, and records on it, before any leave, that
\* the note may be in that conversation from now on. A relay that stops
\* here, or is told to wait by the author's rate, returns to the state
\* before its leave.
Pick ==
    /\ row.st = "owed" /\ inflight = 0
    /\ inflight' = row.a
    /\ tried' = TRUE
    /\ UNCHANGED <<open, asgOf, nextAsg, row, note, live, turn, seen, checkedOpen, takes, badTake, wrongDrop, reowedExpired>>

\* The relay leaves the note, named by the comment and the assignment, and
\* marks the row left only while it is still owed to that assignment.
\*   "ok": left, or found already there (the same note again).
\*   "crash": left, and the relay stopped before the mark.
\*   "full": the conversation holds all the notes it ever may; the row ends.
\* A deleted conversation refuses it: the row is dead for that assignment.
Leave(outcome) ==
    /\ inflight # 0
    /\ LET a == inflight IN
       IF ~live[asgOf[a]]
       THEN /\ row' = IF row.st = "owed" /\ row.a = a THEN [st |-> "dead", a |-> a] ELSE row
            /\ UNCHANGED note
       ELSE IF outcome = "full" /\ note[a] = "absent"
       THEN /\ row' = IF row.st = "owed" /\ row.a = a THEN [st |-> "ended", a |-> a] ELSE row
            /\ UNCHANGED note
       ELSE /\ note' = [note EXCEPT ![a] = IF @ = "absent" THEN "pending" ELSE @]
            /\ row' = IF outcome # "crash" /\ row.st = "owed" /\ row.a = a
                      THEN [st |-> "left", a |-> a] ELSE row
    /\ inflight' = 0
    /\ UNCHANGED <<open, asgOf, nextAsg, live, turn, seen, checkedOpen, takes, badTake, wrongDrop, reowedExpired, tried>>

\* The relay, refused by a deleted conversation, ends that lead assignment
\* in the store, guarded by its id, which recalls the row.
EndDeadLead ==
    /\ row.st = "dead" /\ open = row.a
    /\ open' = 0
    /\ row' = Recall(open)
    /\ UNCHANGED <<asgOf, nextAsg, inflight, note, live, turn, seen, checkedOpen, takes, badTake, wrongDrop, reowedExpired, tried>>

\* The relay settles a recalled row by the old conversation's answer, in
\* the one writer that also takes notes: taken ends it done, expired ends
\* it, pending is withdrawn first. A deleted conversation answers nothing
\* about its notes, so a row whose note may have been left there ends:
\* owing it again could hand it to a second turn. Otherwise it is owed to
\* the lead open now, as a new debt, or dropped when there is none.
Withdraw ==
    /\ row.st = "recall"
    /\ LET a == row.a IN
       IF ~live[asgOf[a]] /\ tried
       THEN /\ row' = [st |-> "ended", a |-> a]
            /\ UNCHANGED <<note, tried>>
       ELSE IF note[a] = "taken"
       THEN /\ row' = [st |-> "done", a |-> a]
            /\ UNCHANGED <<note, tried>>
       ELSE IF note[a] = "expired"
       THEN /\ row' = [st |-> "ended", a |-> a]
            /\ UNCHANGED <<note, tried>>
       ELSE /\ note' = [note EXCEPT ![a] = IF @ = "pending" THEN "withdrawn" ELSE @]
            /\ row' = IF open # 0 THEN [st |-> "owed", a |-> open] ELSE [st |-> "dropped", a |-> a]
            /\ tried' = FALSE
    /\ wrongDrop' = (wrongDrop \/ (open # 0 /\ row'.st = "dropped"))
    /\ reowedExpired' = (reowedExpired \/ (row'.st = "owed" /\ \E x \in Asgs : note[x] = "expired"))
    /\ UNCHANGED <<open, asgOf, nextAsg, inflight, live, turn, seen, checkedOpen, takes, badTake>>

PendingIn(t) == {a \in Asgs : asgOf[a] = t /\ note[a] = "pending"}

\* A turn is admitted in thread t. The host asks the store, through its
\* note gate, whether each relay note's assignment is still the open lead;
\* the conversation retires the refused ones in the same write. With none
\* allowed, the turn takes nothing and is done with notes; otherwise the
\* store's open assignment at the check is recorded.
Allowed(t) == {a \in PendingIn(t) : open = a}

Check(t) ==
    /\ live[t] /\ turn[t] = "idle" /\ PendingIn(t) # {}
    /\ turn' = [turn EXCEPT ![t] = IF Allowed(t) = {} THEN "idle" ELSE "checked"]
    /\ seen' = [seen EXCEPT ![t] = Allowed(t)]
    /\ checkedOpen' = [checkedOpen EXCEPT ![t] = IF Allowed(t) = {} THEN 0 ELSE open]
    /\ note' = [a \in Asgs |-> IF a \in PendingIn(t) \ Allowed(t) THEN "withdrawn" ELSE note[a]]
    /\ UNCHANGED <<open, asgOf, nextAsg, row, inflight, live, takes, badTake, wrongDrop, reowedExpired, tried>>

\* The turn is accepted: it takes each allowed note still pending.
Take(t) ==
    /\ turn[t] = "checked" /\ live[t]
    /\ LET taken == {a \in seen[t] : note[a] = "pending"} IN
       /\ note' = [a \in Asgs |-> IF a \in taken THEN "taken" ELSE note[a]]
       /\ takes' = takes + Cardinality(taken)
       /\ badTake' = (badTake \/ \E a \in taken : a # checkedOpen[t])
    /\ turn' = [turn EXCEPT ![t] = "idle"]
    /\ seen' = [seen EXCEPT ![t] = {}]
    /\ checkedOpen' = [checkedOpen EXCEPT ![t] = 0]
    /\ UNCHANGED <<open, asgOf, nextAsg, row, inflight, live, wrongDrop, reowedExpired, tried>>

\* A turn not accepted after its check takes nothing; the states it leaves
\* are reached anyway, so it is not a separate step.
\* The relay's sweep (also run when the host reports a take) reads a left
\* row's note: a conversation that refuses as deleted makes it dead, taken
\* ends it done, expired ends it. A note the gate withdrew is not an end:
\* its lead is no longer open, so the row is recalled and the recall owes
\* it on. Each end holds only while the row is still left to that lead.
Settle ==
    /\ row.st = "left"
    /\ \/ ~live[asgOf[row.a]]
       \/ note[row.a] \in {"taken", "expired"}
    /\ row' = [st |-> CASE ~live[asgOf[row.a]] -> "dead"
                         [] note[row.a] = "taken" -> "done"
                         [] OTHER -> "ended",
               a |-> row.a]
    /\ UNCHANGED <<open, asgOf, nextAsg, inflight, note, live, turn, seen, checkedOpen, takes, badTake, wrongDrop, reowedExpired, tried>>

\* The row's pending note waits a day with no turn a person starts. (A
\* stray note, left after its row moved on, is retired at its thread's
\* next check or expires unseen; either way nothing is owed for it.)
Expire(a) ==
    /\ a = row.a /\ note[a] = "pending"
    /\ note' = [note EXCEPT ![a] = "expired"]
    /\ UNCHANGED <<open, asgOf, nextAsg, row, inflight, live, turn, seen, checkedOpen, takes, badTake, wrongDrop, reowedExpired, tried>>

\* The thread's conversation is deleted with its notes and their records,
\* a take's among them. Nothing tells the store; the relay finds out when
\* the conversation refuses it.
Delete(t) ==
    /\ live[t]
    /\ live' = [live EXCEPT ![t] = FALSE]
    /\ note' = [a \in Asgs |-> IF asgOf[a] = t /\ note[a] # "absent" THEN "gone" ELSE note[a]]
    /\ turn' = [turn EXCEPT ![t] = "idle"]
    /\ seen' = [seen EXCEPT ![t] = {}]
    /\ checkedOpen' = [checkedOpen EXCEPT ![t] = 0]
    /\ UNCHANGED <<open, asgOf, nextAsg, row, inflight, takes, badTake, wrongDrop, reowedExpired, tried>>

Next ==
    \/ EndLead \/ Comment \/ Pick \/ EndDeadLead \/ Withdraw \/ Settle
    \/ \E outcome \in {"ok", "crash", "full"} : Leave(outcome)
    \/ \E a \in Asgs : Expire(a)
    \/ \E t \in Threads : HandTo(t) \/ Check(t) \/ Take(t) \/ Delete(t)

Spec == Init /\ [][Next]_vars

\* One conversation is deleted at most; a broken model that takes the note
\* twice is checked there and not explored further.
Bounded ==
    /\ Cardinality({t \in Threads : ~live[t]}) <= 1
    /\ takes <= 1

TypeOK ==
    /\ open \in 0..MaxAsg
    /\ asgOf \in [Asgs -> Threads \cup {None}]
    /\ nextAsg \in 1..(MaxAsg + 1)
    /\ row.st \in RowStates /\ row.a \in 0..MaxAsg
    /\ inflight \in 0..MaxAsg
    /\ note \in [Asgs -> NoteStates]
    /\ live \in [Threads -> BOOLEAN]
    /\ turn \in [Threads -> {"idle", "checked"}]
    /\ checkedOpen \in [Threads -> 0..MaxAsg]
    /\ takes \in 0..2
    /\ tried \in BOOLEAN

\* No comment is taken by two turns, in one thread or across threads.
NoDoubleDelivery == takes <= 1

\* A note is taken only by a turn whose check saw its assignment as the
\* open lead (the store's value, recorded at the check).
TakenOnlyByCheckedLead == ~badTake

\* A row is dropped only when no lead is open at that moment.
DropOnlyWithoutLead == ~wrongDrop

\* A comment whose note expired in a lead is never owed again.
ExpiredNeverReowed == ~reowedExpired

\* The store calls a row done only once a turn took its note.
DoneMeansTaken == row.st = "done" => takes >= 1

\* The relay and the turns already started have nothing left to do. Turns
\* a person may still start, expiry and the person's own moves are not
\* work in flight.
RelayOrTurn ==
    \/ Pick \/ EndDeadLead \/ Withdraw \/ Settle
    \/ \E outcome \in {"ok", "crash", "full"} : Leave(outcome)
    \/ \E t \in Threads : Take(t)

Quiet == ~ENABLED RelayOrTurn

\* Once quiet, the comment is ended (taken, expired, refused as full, or
\* dropped with no lead), or waits in the open lead for its next turn.
NoLostDelivery ==
    Quiet =>
        \/ row.st \in {"none", "done", "ended", "dropped"}
        \/ /\ row.st = "left"
           /\ \/ note[row.a] \in {"taken", "expired"}
              \/ open = row.a /\ note[row.a] = "pending"
====
