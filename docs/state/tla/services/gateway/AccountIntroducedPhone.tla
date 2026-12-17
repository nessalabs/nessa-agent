---- MODULE AccountIntroducedPhone ----
\* Two asks from one phone of the signed-in account race to introduce
\* themselves, with the same or another TLS-proved key, while the owner may
\* deny or let a record lapse and the audit file may go away and come back.
\* How the owner hears about the records is PairingWaiting's.
\*
\* Owners, one fact each:
\*  - the credential registry, under its mutation lock, owns which records
\*    exist; `admit_introduction` decides an ask against them, before the
\*    audit and again before the commit;
\*  - the audit file owns `phone-introduced` (written before the commit, keyed
\*    by the ask's invitation id) and `phone-introduction-refused`.
\* The phone has one account key, so `same phone` is every ask here. The
\* decline cool-down is held for the whole run and the open cap (4) is never
\* reached by two asks; both are the domain's and tested there.
EXTENDS Naturals, FiniteSets

VARIABLES key, pc, answer, with, rec, introduced, refusals, auditUp,
          auditFailed, faults
vars == <<key, pc, answer, with, rec, introduced, refusals, auditUp,
          auditFailed, faults>>

Asks == {1, 2}
Keys == {"k1", "k2"}
Pcs == {"idle", "admitted", "audited", "done"}
Answers == {"none", "created", "existing", "refused", "unavailable"}
Recs == {"none", "open", "denied", "expired"}
MaxFaults == 1

\* Implementation switches. Each negative control turns one off.
Recheck == TRUE           \* the commit decides the ask again under the lock
MatchAfterAudit == TRUE   \* the recheck answers a matching record with it

\* admit_introduction against the records as they stand.
Match(k) == {i \in Asks : rec[i] = "open" /\ key[i] = k}
Declined == \E i \in Asks : rec[i] = "denied"
Busy(k) == \E i \in Asks : rec[i] = "open" /\ key[i] # k

Init ==
    /\ key \in {k \in [Asks -> Keys] : k[1] = "k1"}
    /\ pc = [a \in Asks |-> "idle"]
    /\ answer = [a \in Asks |-> "none"]
    /\ with = [a \in Asks |-> 0]
    /\ rec = [a \in Asks |-> "none"]
    /\ introduced = {}
    /\ refusals = {}
    /\ auditUp = TRUE
    /\ auditFailed = [a \in Asks |-> FALSE]
    /\ faults = 0

\* Answer `a` refused with its cause, audited, or unavailable without the audit.
Refuse(a) ==
    /\ pc' = [pc EXCEPT ![a] = "done"]
    /\ IF auditUp
          THEN /\ refusals' = refusals \cup {a}
               /\ answer' = [answer EXCEPT ![a] = "refused"]
               /\ UNCHANGED auditFailed
          ELSE /\ answer' = [answer EXCEPT ![a] = "unavailable"]
               /\ auditFailed' = [auditFailed EXCEPT ![a] = TRUE]
               /\ UNCHANGED refusals

AnswerExisting(a) ==
    /\ \E i \in Match(key[a]) : with' = [with EXCEPT ![a] = i]
    /\ answer' = [answer EXCEPT ![a] = "existing"]
    /\ pc' = [pc EXCEPT ![a] = "done"]

\* First decision, under the mutation lock.
Admit(a) ==
    /\ pc[a] = "idle"
    /\ IF Match(key[a]) # {}
          THEN /\ AnswerExisting(a)
               /\ UNCHANGED <<refusals, auditFailed>>
          ELSE IF Declined \/ Busy(key[a])
             THEN /\ Refuse(a) /\ UNCHANGED with
             ELSE /\ pc' = [pc EXCEPT ![a] = "admitted"]
                  /\ UNCHANGED <<answer, with, refusals, auditFailed>>
    /\ UNCHANGED <<key, rec, introduced, auditUp, faults>>

\* phone-introduced for this ask's invitation id, outside the lock.
Audit(a) ==
    /\ pc[a] = "admitted"
    /\ IF auditUp
          THEN /\ introduced' = introduced \cup {a}
               /\ pc' = [pc EXCEPT ![a] = "audited"]
               /\ UNCHANGED <<answer, auditFailed>>
          ELSE /\ answer' = [answer EXCEPT ![a] = "unavailable"]
               /\ auditFailed' = [auditFailed EXCEPT ![a] = TRUE]
               /\ pc' = [pc EXCEPT ![a] = "done"]
               /\ UNCHANGED introduced
    /\ UNCHANGED <<key, with, rec, refusals, auditUp, faults>>

\* Second decision, under the mutation lock again, then the commit.
Commit(a) ==
    /\ pc[a] = "audited"
    /\ IF Recheck /\ Match(key[a]) # {}
          THEN IF MatchAfterAudit
                  THEN /\ AnswerExisting(a)
                       /\ UNCHANGED <<rec, refusals, auditFailed>>
                  \* Before the fix: a stale revision, answered unavailable
                  \* and audited as a refusal.
                  ELSE /\ pc' = [pc EXCEPT ![a] = "done"]
                       /\ answer' = [answer EXCEPT ![a] = "unavailable"]
                       /\ refusals' = IF auditUp THEN refusals \cup {a} ELSE refusals
                       /\ UNCHANGED <<with, rec, auditFailed>>
          ELSE IF Recheck /\ (Declined \/ Busy(key[a]))
             THEN /\ Refuse(a) /\ UNCHANGED <<with, rec>>
             ELSE /\ rec' = [rec EXCEPT ![a] = "open"]
                  /\ answer' = [answer EXCEPT ![a] = "created"]
                  /\ pc' = [pc EXCEPT ![a] = "done"]
                  /\ UNCHANGED <<with, refusals, auditFailed>>
    /\ UNCHANGED <<key, introduced, auditUp, faults>>

OwnerDenies(i) ==
    /\ rec[i] = "open"
    /\ rec' = [rec EXCEPT ![i] = "denied"]
    /\ UNCHANGED <<key, pc, answer, with, introduced, refusals, auditUp,
                   auditFailed, faults>>

Lapses(i) ==
    /\ rec[i] = "open"
    /\ rec' = [rec EXCEPT ![i] = "expired"]
    /\ UNCHANGED <<key, pc, answer, with, introduced, refusals, auditUp,
                   auditFailed, faults>>

AuditLost ==
    /\ auditUp /\ faults < MaxFaults
    /\ auditUp' = FALSE /\ faults' = faults + 1
    /\ UNCHANGED <<key, pc, answer, with, rec, introduced, refusals, auditFailed>>

AuditBack ==
    /\ ~auditUp /\ auditUp' = TRUE
    /\ UNCHANGED <<key, pc, answer, with, rec, introduced, refusals,
                   auditFailed, faults>>

Next ==
    \/ \E a \in Asks : Admit(a) \/ Audit(a) \/ Commit(a)
    \/ \E i \in Asks : OwnerDenies(i) \/ Lapses(i)
    \/ AuditLost \/ AuditBack

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ key \in {k \in [Asks -> Keys] : k[1] = "k1"}
    /\ pc \in [Asks -> Pcs]
    /\ answer \in [Asks -> Answers]
    /\ with \in [Asks -> 0..2]
    /\ rec \in [Asks -> Recs]
    /\ introduced \subseteq Asks
    /\ refusals \subseteq Asks
    /\ auditFailed \in [Asks -> BOOLEAN]
    /\ faults \in 0..MaxFaults

\* The phone has at most one open record, whatever the interleaving.
OneOpenPerPhone == Cardinality({i \in Asks : rec[i] = "open"}) <= 1

\* A record is claimed for the key its own ask proved, and is audited first.
CommitAudited == \A i \in Asks : rec[i] # "none" => i \in introduced

\* An existing record is only ever answered to an ask for the same key.
ExistingMatches ==
    \A a \in Asks : answer[a] = "existing" =>
        with[a] \in Asks /\ key[with[a]] = key[a] /\ rec[with[a]] # "none"

\* Unavailable means the audit file could not take the outcome, never that
\* the same phone and key asked twice at once.
UnavailableOnlyWhenUnaudited ==
    \A a \in Asks : answer[a] = "unavailable" => auditFailed[a]

\* Readers pair audits by invitation id: every finished phone-introduced is
\* its record, a refusal, an ask answered with the record already there, or
\* an ask answered unavailable because the refusal could not be written.
IntroducedAccounted ==
    \A a \in introduced : pc[a] = "done" =>
        \/ rec[a] # "none"
        \/ a \in refusals
        \/ answer[a] = "existing"
        \/ answer[a] = "unavailable" /\ auditFailed[a]

====
