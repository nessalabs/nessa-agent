---- MODULE AuthorityUnderFaults ---------------------------------------------
\* Enterprise layer, ENT-8: what the stress harness may conclude from the
\* answers a served authority gives while it is paused, its store refuses
\* writes, and several writers race one revision.
\*
\* Each writer reads the record's revision and sends one change that expects
\* it. The authority takes a request off its socket only while it runs; a
\* paused authority keeps every request queued and takes it later. A writer
\* that waits too long gives up: its request may still commit after that, and
\* the answer is lost. The store commits only the change whose expected
\* revision is the record's, and commits nothing while it is unavailable.
\* Every commit appends one audit entry in the same write.
EXTENDS Integers, FiniteSets, TLC

Writers == {"w1", "w2"}
MaxRev == 2

\* Design choices; a negative control is one edit.
CheckExpected == TRUE  \* FALSE: the store commits whatever revision a change expects
HoldOnRefusal == TRUE  \* FALSE: an unavailable store writes the change and answers unavailable
CountLost == TRUE      \* FALSE: the harness counts a lost answer as "nothing changed"

VARIABLES
  rev,       \* the record's revision, 0 before the first commit   owner: the store
  audit,     \* commits the audit log holds, by resulting revision owner: the store
  running,   \* the authority takes requests off its socket       owner: the harness (pause)
  available, \* the store can write a change with its audit       owner: the harness (fault)
  req,       \* per writer: none, or the revision it expects       owner: the writer
  queued,    \* writers whose request waits on the socket          owner: the network
  answer     \* per writer: what the writer saw                    owner: the writer

vars == <<rev, audit, running, available, req, queued, answer>>

Answers == {"none", "waiting", "committed", "conflict", "unavailable", "lost"}

Init ==
  /\ rev = 0 /\ audit = {}
  /\ running = TRUE /\ available = TRUE
  /\ req = [w \in Writers |-> -1]
  /\ queued = {}
  /\ answer = [w \in Writers |-> "none"]

\* A writer reads some revision the record has had and sends a change that
\* expects it; two writers that read the same revision race.
Send(w, e) ==
  /\ answer[w] = "none" /\ e \in 0..rev
  /\ req' = [req EXCEPT ![w] = e]
  /\ queued' = queued \cup {w}
  /\ answer' = [answer EXCEPT ![w] = "waiting"]
  /\ UNCHANGED <<rev, audit, running, available>>

Commits(w) == (~CheckExpected \/ req[w] = rev) /\ rev < MaxRev

\* The authority takes one queued request. A writer that gave up gets no
\* answer, but its change is decided all the same.
Take(w) ==
  /\ running /\ w \in queued
  /\ queued' = queued \ {w}
  /\ LET writes == Commits(w) /\ (available \/ ~HoldOnRefusal)
         said == IF ~available THEN "unavailable"
                 ELSE IF Commits(w) THEN "committed" ELSE "conflict"
     IN /\ rev' = IF writes THEN rev + 1 ELSE rev
        /\ audit' = IF writes THEN audit \cup {[by |-> w, at |-> rev + 1]} ELSE audit
        /\ answer' = IF answer[w] = "waiting"
                       THEN [answer EXCEPT ![w] = said]
                       ELSE answer
  /\ UNCHANGED <<running, available, req>>

GiveUp(w) ==
  /\ answer[w] = "waiting"
  /\ answer' = [answer EXCEPT ![w] = "lost"]
  /\ UNCHANGED <<rev, audit, running, available, req, queued>>

Pause == running /\ running' = FALSE /\ UNCHANGED <<rev, audit, available, req, queued, answer>>
Resume == ~running /\ running' = TRUE /\ UNCHANGED <<rev, audit, available, req, queued, answer>>
StoreDown == available /\ available' = FALSE /\ UNCHANGED <<rev, audit, running, req, queued, answer>>
StoreUp == ~available /\ available' = TRUE /\ UNCHANGED <<rev, audit, running, req, queued, answer>>

Next ==
  \/ Pause \/ Resume \/ StoreDown \/ StoreUp
  \/ \E w \in Writers : Take(w) \/ GiveUp(w) \/ \E e \in 0..MaxRev : Send(w, e)

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ rev \in 0..MaxRev
  /\ audit \subseteq [by : Writers, at : 1..MaxRev]
  /\ running \in BOOLEAN /\ available \in BOOLEAN
  /\ req \in [Writers -> -1..MaxRev]
  /\ queued \subseteq Writers
  /\ answer \in [Writers -> Answers]

Seen(a) == {w \in Writers : answer[w] = a}
Unknown == {w \in Writers : answer[w] \in {"waiting", "lost"}}

\* What the harness checks at rest: every commit a writer saw is in the audit
\* log, and the log holds no commit beyond those plus the answers nobody saw.
\* Without CountLost the harness would demand an exact match.
AnswersMatchAudit ==
  /\ \A w \in Seen("committed") : \E e \in audit : e.by = w
  /\ Cardinality(audit) <= Cardinality(Seen("committed"))
       + (IF CountLost THEN Cardinality(Unknown) ELSE 0)

\* An unavailable or conflicting answer left no audit entry behind.
RefusalsWroteNothing ==
  \A w \in Seen("unavailable") \cup Seen("conflict") : ~\E e \in audit : e.by = w

\* Of writers that expected the same revision, at most one committed.
OneWinnerPerRevision ==
  \A a, b \in Writers :
    (a # b /\ req[a] = req[b] /\ req[a] >= 0
       /\ (\E e \in audit : e.by = a) /\ (\E e \in audit : e.by = b)) => FALSE

\* The revision is the number of commits, so it never goes down.
RevisionIsCommitCount == rev = Cardinality(audit)

\* Reachability witnesses: each is broken on purpose by a probe.
NoLateCommit == ~\E w \in Writers : answer[w] = "lost" /\ \E e \in audit : e.by = w
NoRaceLost == ~\E a, b \in Writers :
  a # b /\ req[a] = req[b] /\ answer[a] = "committed" /\ answer[b] = "conflict"
NoUnavailableAnswer == Seen("unavailable") = {}

Witness == TRUE
==============================================================================
