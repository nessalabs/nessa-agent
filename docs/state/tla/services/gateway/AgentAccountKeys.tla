---------------------------- MODULE AgentAccountKeys ----------------------------
EXTENDS Naturals

CONSTANTS Sets, None

Locking == TRUE      \* FALSE: a key change and a removal of one account run at once
SecretFirst == TRUE  \* FALSE: a change records its request and the flag before it writes the key
Restore == TRUE      \* FALSE: a change whose commit fails leaves the key it wrote
ActiveOnly == TRUE   \* FALSE: a key change does not look whether the account is being removed
ReadLocked == TRUE   \* FALSE: a launch reads the key without waiting for a change in flight to commit or put back

VARIABLES secret, flag, rev, row, lock, pc, expected, recorded, answered, last, leftover, crashes, prior, removal, used

vars == <<secret, flag, rev, row, lock, pc, expected, recorded, answered, last, leftover, crashes, prior, removal, used>>

ControlScope == rev <= 3 /\ crashes <= 1

Remover == "remover"
Holders == Sets \cup {Remover}
Steps == {"idle", "begun", "locked", "wrote", "recorded", "committed", "done"}
Rows == {"active", "removing", "gone"}
Removals == {"idle", "marked", "cleared", "done"}

TypeOK ==
  /\ secret \in Sets \cup {None}
  /\ flag \in BOOLEAN
  /\ rev \in Nat
  /\ row \in Rows
  /\ lock \in Holders \cup {None}
  /\ pc \in [Sets -> Steps]
  /\ expected \in [Sets -> Nat]
  /\ recorded \in [Sets -> BOOLEAN]
  /\ answered \in [Sets -> {"none", "applied", "conflict", "failed", "refused"}]
  /\ last \in Sets \cup {None}
  /\ leftover \in BOOLEAN
  /\ crashes \in Nat
  /\ prior \in [Sets -> Sets \cup {None}]
  /\ removal \in Removals
  /\ used \in Sets \cup {None}

Init ==
  /\ secret = None
  /\ flag = FALSE
  /\ rev = 0
  /\ row = "active"
  /\ lock = None
  /\ pc = [r \in Sets |-> "idle"]
  /\ expected = [r \in Sets |-> 0]
  /\ recorded = [r \in Sets |-> FALSE]
  /\ answered = [r \in Sets |-> "none"]
  /\ last = None
  /\ leftover = FALSE
  /\ crashes = 0
  /\ prior = [r \in Sets |-> None]
  /\ removal = "idle"
  /\ used = None

CanLock == ~Locking \/ lock = None
Take(h) == lock' = IF Locking THEN h ELSE lock
Free == lock' = IF Locking THEN None ELSE lock
Move(r, to) == pc' = [pc EXCEPT ![r] = to]
Admits == ~ActiveOnly \/ row = "active"

Begin(r) ==
  /\ pc[r] = "idle" /\ answered[r] = "none" /\ row # "gone"
  /\ Move(r, "begun")
  /\ expected' = IF recorded[r] THEN expected ELSE [expected EXCEPT ![r] = rev]
  /\ UNCHANGED <<used, secret, flag, rev, row, lock, recorded, answered, last, leftover, crashes, prior, removal>>

Replay(r) ==
  /\ pc[r] = "begun" /\ recorded[r] /\ CanLock
  /\ Move(r, "committed") /\ Take(r)
  /\ UNCHANGED <<used, secret, flag, rev, row, expected, recorded, answered, last, leftover, crashes, prior, removal>>

Refuse(r) ==
  /\ pc[r] = "begun" /\ ~recorded[r] /\ CanLock /\ ~Admits
  /\ Move(r, "done")
  /\ answered' = [answered EXCEPT ![r] = "refused"]
  /\ UNCHANGED <<used, secret, flag, rev, row, lock, expected, recorded, last, leftover, crashes, prior, removal>>

Stale(r) ==
  /\ pc[r] = "begun" /\ ~recorded[r] /\ CanLock /\ Admits /\ rev # expected[r]
  /\ Move(r, "done")
  /\ answered' = [answered EXCEPT ![r] = "conflict"]
  /\ UNCHANGED <<used, secret, flag, rev, row, lock, expected, recorded, last, leftover, crashes, prior, removal>>

Go(r) ==
  /\ pc[r] = "begun" /\ ~recorded[r] /\ CanLock /\ Admits /\ rev = expected[r]
  /\ Move(r, "locked") /\ Take(r)
  /\ UNCHANGED <<used, secret, flag, rev, row, expected, recorded, answered, last, leftover, crashes, prior, removal>>

Write(r) ==
  /\ pc[r] = IF SecretFirst THEN "locked" ELSE "recorded"
  /\ secret' = r
  /\ prior' = [prior EXCEPT ![r] = secret]
  /\ Move(r, IF SecretFirst THEN "wrote" ELSE "committed")
  /\ UNCHANGED <<used, flag, rev, row, lock, expected, recorded, answered, last, leftover, crashes, removal>>

Commit(r) ==
  /\ pc[r] = IF SecretFirst THEN "wrote" ELSE "locked"
  /\ IF rev = expected[r] /\ row # "gone"
       THEN /\ rev' = rev + 1
            /\ flag' = TRUE
            /\ recorded' = [recorded EXCEPT ![r] = TRUE]
            /\ last' = r
            /\ leftover' = FALSE
            /\ Move(r, IF SecretFirst THEN "committed" ELSE "recorded")
            /\ UNCHANGED <<used, answered, lock, secret>>
       ELSE /\ Move(r, "done")
            /\ answered' = [answered EXCEPT ![r] = "conflict"]
            /\ Free
            /\ secret' = IF SecretFirst /\ Restore THEN prior[r] ELSE secret
            /\ UNCHANGED <<used, rev, flag, recorded, last, leftover>>
  /\ UNCHANGED <<used, row, expected, crashes, prior, removal>>

Reply(r) ==
  /\ pc[r] = "committed"
  /\ Move(r, "done")
  /\ answered' = [answered EXCEPT ![r] = "applied"]
  /\ Free
  /\ UNCHANGED <<used, secret, flag, rev, row, expected, recorded, last, leftover, crashes, prior, removal>>

Fail(r) ==
  /\ SecretFirst /\ pc[r] = "wrote"
  /\ \/ /\ secret' = IF Restore THEN prior[r] ELSE secret
        /\ UNCHANGED leftover
     \/ /\ secret' = secret
        /\ leftover' = TRUE
  /\ Move(r, "done")
  /\ answered' = [answered EXCEPT ![r] = "failed"]
  /\ Free
  /\ crashes' = crashes + 1
  /\ UNCHANGED <<used, flag, rev, row, expected, recorded, last, prior, removal>>

Mark ==
  /\ removal = "idle" /\ row = "active" /\ CanLock
  /\ row' = "removing" /\ rev' = rev + 1
  /\ removal' = "marked"
  /\ UNCHANGED <<used, secret, flag, lock, pc, expected, recorded, answered, last, leftover, crashes, prior>>

ClearKey ==
  /\ removal = "marked" /\ CanLock
  /\ secret' = None /\ flag' = FALSE
  /\ removal' = "cleared"
  /\ UNCHANGED <<used, rev, row, lock, pc, expected, recorded, answered, last, leftover, crashes, prior>>

DeleteRow ==
  /\ removal = "cleared" /\ CanLock
  /\ row' = "gone"
  /\ removal' = "done"
  /\ UNCHANGED <<used, secret, flag, rev, lock, pc, expected, recorded, answered, last, leftover, crashes, prior>>

Crash ==
  /\ \/ \E r \in Sets : pc[r] \in {"begun", "locked", "wrote", "recorded", "committed"}
     \/ removal \in {"marked", "cleared"}
  /\ leftover' = (leftover \/ \E r \in Sets : pc[r] = "wrote")
  /\ pc' = [r \in Sets |-> IF pc[r] = "done" THEN "done" ELSE "idle"]
  /\ removal' = IF row = "removing" THEN "marked" ELSE removal
  /\ lock' = None
  /\ crashes' = crashes + 1
  /\ UNCHANGED <<used, secret, flag, rev, row, expected, recorded, answered, last, prior>>

\* A chat's agent starts on the account and reads its key, the one
\* credential it runs with. The read takes the change lock, so it waits for a
\* change in flight to commit or put the key back. One read, before any
\* crash, keeps the state space in bounds: the lock lives in one process, and
\* what a crash leaves is `leftover`'s rule.
LaunchRead ==
  /\ used = None /\ row = "active" /\ secret # None /\ crashes = 0
  /\ ~ReadLocked \/ lock = None
  /\ used' = secret
  /\ UNCHANGED <<secret, flag, rev, row, lock, pc, expected, recorded, answered, last, leftover, crashes, prior, removal>>

Next ==
  \/ Crash \/ Mark \/ ClearKey \/ DeleteRow \/ LaunchRead
  \/ \E r \in Sets : Begin(r) \/ Replay(r) \/ Refuse(r) \/ Stale(r) \/ Go(r) \/ Write(r) \/ Commit(r) \/ Fail(r) \/ Reply(r)

Spec == Init /\ [][Next]_vars

Writing == \E r \in Sets : pc[r] \in {"wrote", "recorded"}

KeyIsLastAnswer ==
  (row = "active" /\ last # None /\ answered[last] = "applied" /\ ~leftover /\ ~Writing)
    => secret = last

FlagMeansKey ==
  (row = "active" /\ lock = None /\ ~leftover /\ ~Writing) => (flag <=> secret # None)

RunsOnAnsweredKey ==
  used \in Sets => recorded[used]

NoKeyWithoutRow ==
  row = "gone" => secret = None

Witness == TRUE
=============================================================================
