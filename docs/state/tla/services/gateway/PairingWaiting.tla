---- MODULE PairingWaiting ----
\* One owner connection's `pairing.waiting` forwarder: it reads the open
\* introductions, sends them, and sleeps until the introductions-changed
\* signal moves, the earliest expiry passes or its retry timer fires.
\*
\* Owners, one fact each:
\*  - the snapshot read answers with the records or with an error, and the
\*    error's kind says whether it can pass: the admission code through
\*    `waiting_admission`, the read's own error through `waiting_refusal`;
\*  - the forwarder owns only its wait: how many reads in a row failed and
\*    how long it sleeps before the next.
\* A change on the signal wakes the forwarder at once even while it waits
\* out a retry, because a change is new work, not a repeat of the failure.
EXTENDS Naturals

VARIABLES fw, last, fails, delay, reads, closed
vars == <<fw, last, fails, delay, reads, closed>>

\* Read outcomes. Busy and a stale revision are the registry's;
\* policyUnavailable is an owner authorization that could not be evaluated, or
\* an admission answered temporarily_unavailable;
\* denied and revoked are standing refusals of the session.
Outcomes == {"ok", "busy", "policyUnavailable", "denied", "revoked"}
Passing == {"busy", "policyUnavailable"}
Base == 1
Cap == 4
MaxReads == 4

\* Implementation switches. Each negative control turns one off.
RetryPolicyErrors == TRUE \* a policy authority that could not answer is retried
GrowingWait == TRUE       \* the retry wait doubles up to the cap

Retried == IF RetryPolicyErrors THEN Passing ELSE {"busy"}

Min(a, b) == IF a < b THEN a ELSE b
RECURSIVE Pow2(_)
Pow2(n) == IF n = 0 THEN 1 ELSE 2 * Pow2(n - 1)
Wait(n) == IF GrowingWait THEN Min(Base * Pow2(n - 1), Cap) ELSE Base

Init ==
    /\ fw = "reading"
    /\ last = "none"
    /\ fails = 0
    /\ delay = 0
    /\ reads = 0
    /\ closed = FALSE

\* One read: send it and sleep until a change or the earliest expiry; after a
\* passing failure sleep Wait(fails); stop on a standing refusal.
Read ==
    /\ fw = "reading" /\ reads < MaxReads
    /\ \E o \in Outcomes :
         /\ last' = o
         /\ reads' = reads + 1
         /\ IF o = "ok"
               THEN /\ fails' = 0 /\ delay' = 0 /\ fw' = "waiting"
               ELSE IF o \in Retried
                  THEN /\ fails' = fails + 1
                       /\ delay' = Wait(fails + 1)
                       /\ fw' = "waiting"
                  ELSE /\ fw' = "stopped" /\ UNCHANGED <<fails, delay>>
    /\ UNCHANGED closed

\* The signal moves, the expiry passes or the retry timer fires.
Wake ==
    /\ fw = "waiting"
    /\ fw' = "reading"
    /\ UNCHANGED <<last, fails, delay, reads, closed>>

Close ==
    /\ ~closed
    /\ closed' = TRUE /\ fw' = "stopped"
    /\ UNCHANGED <<last, fails, delay, reads>>

Next == Read \/ Wake \/ Close

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ fw \in {"reading", "waiting", "stopped"}
    /\ last \in Outcomes \cup {"none"}
    /\ fails \in 0..MaxReads
    /\ delay \in 0..Cap
    /\ reads \in 0..MaxReads
    /\ closed \in BOOLEAN

\* The forwarder stops only on a standing refusal or a closed connection.
StopsOnlyWhenRefused ==
    fw = "stopped" => closed \/ last \notin Passing \cup {"ok", "none"}

\* Failures in a row wait longer, up to the cap; a good read resets the count.
WaitGrows ==
    /\ delay <= Cap
    /\ (fw = "waiting" /\ last \in Passing /\ fails >= 2) => delay >= Min(2 * Base, Cap)
    /\ last = "ok" => fails = 0
====
