---------------------------- MODULE ModelAccountKeys ----------------------------
EXTENDS Naturals

CONSTANTS Sets, Clears, None

Locking == TRUE      \* FALSE: two key changes of one organization run at once
SecretFirst == TRUE  \* FALSE: a change records its request and the flag before it writes or deletes the key
Reqs == Sets \cup Clears

VARIABLES secret, flag, rev, lock, pc, expected, recorded, answered, last, leftover, crashes

vars == <<secret, flag, rev, lock, pc, expected, recorded, answered, last, leftover, crashes>>

ControlScope == rev <= 2 /\ crashes <= 1

Effect(r) == IF r \in Sets THEN r ELSE None
Steps == {"idle", "begun", "locked", "wrote", "recorded", "committed", "done"}

TypeOK ==
  /\ secret \in Sets \cup {None}
  /\ flag \in BOOLEAN
  /\ rev \in Nat
  /\ lock \in Reqs \cup {None}
  /\ pc \in [Reqs -> Steps]
  /\ expected \in [Reqs -> Nat]
  /\ recorded \in [Reqs -> BOOLEAN]
  /\ answered \in [Reqs -> {"none", "applied", "conflict"}]
  /\ last \in Reqs \cup {None}
  /\ leftover \in BOOLEAN
  /\ crashes \in Nat

Init ==
  /\ secret = None
  /\ flag = FALSE
  /\ rev = 0
  /\ lock = None
  /\ pc = [r \in Reqs |-> "idle"]
  /\ expected = [r \in Reqs |-> 0]
  /\ recorded = [r \in Reqs |-> FALSE]
  /\ answered = [r \in Reqs |-> "none"]
  /\ last = None
  /\ leftover = FALSE
  /\ crashes = 0

CanLock == ~Locking \/ lock = None
Take(r) == lock' = IF Locking THEN r ELSE lock
Free == lock' = IF Locking THEN None ELSE lock
Move(r, to) == pc' = [pc EXCEPT ![r] = to]

Begin(r) ==
  /\ pc[r] = "idle" /\ answered[r] = "none"
  /\ Move(r, "begun")
  /\ expected' = IF recorded[r] THEN expected ELSE [expected EXCEPT ![r] = rev]
  /\ UNCHANGED <<secret, flag, rev, lock, recorded, answered, last, leftover, crashes>>

Replay(r) ==
  /\ pc[r] = "begun" /\ recorded[r] /\ CanLock
  /\ Move(r, "committed") /\ Take(r)
  /\ UNCHANGED <<secret, flag, rev, expected, recorded, answered, last, leftover, crashes>>

Stale(r) ==
  /\ pc[r] = "begun" /\ ~recorded[r] /\ CanLock /\ rev # expected[r]
  /\ Move(r, "done")
  /\ answered' = [answered EXCEPT ![r] = "conflict"]
  /\ UNCHANGED <<secret, flag, rev, lock, expected, recorded, last, leftover, crashes>>

Go(r) ==
  /\ pc[r] = "begun" /\ ~recorded[r] /\ CanLock /\ rev = expected[r]
  /\ Move(r, "locked") /\ Take(r)
  /\ UNCHANGED <<secret, flag, rev, expected, recorded, answered, last, leftover, crashes>>

Write(r) ==
  /\ pc[r] = IF SecretFirst THEN "locked" ELSE "recorded"
  /\ secret' = Effect(r)
  /\ Move(r, IF SecretFirst THEN "wrote" ELSE "committed")
  /\ UNCHANGED <<flag, rev, lock, expected, recorded, answered, last, leftover, crashes>>

Commit(r) ==
  /\ pc[r] = IF SecretFirst THEN "wrote" ELSE "locked"
  /\ IF rev = expected[r]
       THEN /\ rev' = rev + 1
            /\ flag' = (r \in Sets)
            /\ recorded' = [recorded EXCEPT ![r] = TRUE]
            /\ last' = r
            /\ leftover' = FALSE
            /\ Move(r, IF SecretFirst THEN "committed" ELSE "recorded")
            /\ UNCHANGED <<answered, lock>>
       ELSE /\ Move(r, "done")
            /\ answered' = [answered EXCEPT ![r] = "conflict"]
            /\ Free
            /\ UNCHANGED <<rev, flag, recorded, last, leftover>>
  /\ UNCHANGED <<secret, expected, crashes>>

Reply(r) ==
  /\ pc[r] = "committed"
  /\ Move(r, "done")
  /\ answered' = [answered EXCEPT ![r] = "applied"]
  /\ Free
  /\ UNCHANGED <<secret, flag, rev, expected, recorded, last, leftover, crashes>>

Crash ==
  /\ \E r \in Reqs : pc[r] \in {"begun", "locked", "wrote", "recorded", "committed"}
  /\ leftover' = (leftover \/ \E r \in Reqs : pc[r] = "wrote")
  /\ pc' = [r \in Reqs |-> IF pc[r] = "done" THEN "done" ELSE "idle"]
  /\ lock' = None
  /\ crashes' = crashes + 1
  /\ UNCHANGED <<secret, flag, rev, expected, recorded, answered, last>>

Next ==
  \/ Crash
  \/ \E r \in Reqs : Begin(r) \/ Replay(r) \/ Stale(r) \/ Go(r) \/ Write(r) \/ Commit(r) \/ Reply(r)

Spec == Init /\ [][Next]_vars

Writing == \E r \in Reqs : pc[r] \in {"wrote", "recorded"}

KeyIsLastAnswer ==
  (last # None /\ answered[last] = "applied" /\ ~leftover /\ ~Writing)
    => secret = Effect(last)

FlagMeansKey ==
  (lock = None /\ ~leftover /\ ~Writing) => (flag <=> secret # None)

Witness == TRUE
=============================================================================
