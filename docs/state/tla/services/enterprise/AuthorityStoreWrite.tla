---- MODULE AuthorityStoreWrite ------------------------------------------------
\* Enterprise layer, E1: one write to the enterprise authority's SQL store.
\*
\* The served enterprise S and organization X's enterprise of one O live in
\* one database. Writer J joins X into S: it reads S and O inside its
\* transaction, then commits S with O's people and retires O. Writer B binds a
\* new person into O at the same time. Writer F founds a new enterprise that
\* happens to pick the id O. Any writer can lose its connection before it
\* commits, and a newer authority replica can take the store's fence at any
\* time; J and B run on the old replica.
EXTENDS Integers, FiniteSets, TLC

\* Design choices; a negative control is one edit.
WriteLock == TRUE    \* FALSE: a write reads without taking the store's write row
AuditInTx == TRUE    \* FALSE: the audit entry is written after the commit
FenceHeld == TRUE    \* FALSE: the fence row is read without holding it to the commit
IdsKept == TRUE      \* FALSE: a retired id counts as free again

Writers == {"J", "B", "F"}

VARIABLES
  rev,       \* committed revision of each id, 0 for none       owner: the store
  people,    \* committed people of each id                      owner: the store
  live,      \* ids that hold a current record                   owner: the store
  audit,     \* <<id, revision>> pairs with an audit entry       owner: the store
  lock,      \* writer holding the write row, or "none"          owner: the store
  fence,     \* the store's fence epoch                          owner: the store
  pc,        \* each writer's step                               owner: the writer
  seen,      \* each writer's snapshot: revisions and O's people owner: the writer
  started,   \* fence each writer saw when it started            owner: the writer
  retired,   \* ghost: ids once retired
  stale,     \* ghost: a writer committed under a fence it no longer held
  refused    \* ghost: writers whose commit was refused

vars == <<rev, people, live, audit, lock, fence, pc, seen, started, retired, stale, refused>>

Ids == {"S", "O"}
Epoch(w) == 1

Init ==
  /\ rev = [i \in Ids |-> 1]
  /\ people = [i \in Ids |-> IF i = "S" THEN {"a"} ELSE {"x1"}]
  /\ live = Ids
  /\ audit = {<<"S", 1>>, <<"O", 1>>}
  /\ lock = "none"
  /\ fence = 1
  /\ pc = [w \in Writers |-> "idle"]
  /\ seen = [w \in Writers |-> [s |-> 0, o |-> 0, op |-> {}]]
  /\ started = [w \in Writers |-> 0]
  /\ retired = {}
  /\ stale = FALSE
  /\ refused = {}

Unlocked(w) == ~WriteLock \/ lock \in {"none", w}

\* A writer opens its transaction, takes the write row and reads the fence,
\* holding the fence row until it commits.
Begin(w) ==
  /\ pc[w] = "idle"
  /\ WriteLock => lock = "none"
  /\ IF Epoch(w) >= fence
       THEN /\ pc' = [pc EXCEPT ![w] = "read"]
            /\ lock' = IF WriteLock THEN w ELSE lock
       ELSE /\ pc' = [pc EXCEPT ![w] = "done"]
            /\ lock' = lock
  /\ started' = [started EXCEPT ![w] = fence]
  /\ UNCHANGED <<rev, people, live, audit, fence, seen, retired, stale, refused>>

\* It reads what its decision needs.
Read(w) ==
  /\ pc[w] = "read"
  /\ seen' = [seen EXCEPT ![w] = [s |-> rev["S"], o |-> rev["O"], op |-> people["O"]]]
  /\ pc' = [pc EXCEPT ![w] = "commit"]
  /\ UNCHANGED <<rev, people, live, audit, lock, fence, started, retired, stale, refused>>

Fenced(w) == started[w] = Epoch(w)
Used(i) == i \in live \/ (IdsKept /\ i \in retired)

Finish(w, auditNow) ==
  /\ pc' = [pc EXCEPT ![w] = IF AuditInTx THEN "done" ELSE "audit"]
  /\ lock' = IF lock = w THEN "none" ELSE lock
  /\ stale' = (stale \/ Epoch(w) < fence)
  /\ audit' = IF AuditInTx THEN audit \cup auditNow ELSE audit

\* J commits the join: S gains the people it read in O, and O is retired.
CommitJoin ==
  /\ pc["J"] = "commit" /\ Unlocked("J") /\ Fenced("J")
  /\ "O" \in live /\ rev["S"] = seen["J"].s
  /\ rev' = [rev EXCEPT !["S"] = @ + 1]
  /\ people' = [people EXCEPT !["S"] = @ \cup seen["J"].op]
  /\ live' = live \ {"O"}
  /\ retired' = retired \cup {"O"}
  /\ Finish("J", {<<"S", rev["S"] + 1>>})
  /\ UNCHANGED <<fence, seen, started, refused>>

\* B commits a bind into O.
CommitBind ==
  /\ pc["B"] = "commit" /\ Unlocked("B") /\ Fenced("B")
  /\ "O" \in live /\ rev["O"] = seen["B"].o
  /\ rev' = [rev EXCEPT !["O"] = @ + 1]
  /\ people' = [people EXCEPT !["O"] = @ \cup {"x2"}]
  /\ Finish("B", {<<"O", rev["O"] + 1>>})
  /\ UNCHANGED <<live, retired, fence, seen, started, refused>>

\* F founds a new enterprise under the id O if the store finds it free.
CommitFound ==
  /\ pc["F"] = "commit" /\ Unlocked("F") /\ Fenced("F")
  /\ ~Used("O")
  /\ rev' = [rev EXCEPT !["O"] = 1]
  /\ people' = [people EXCEPT !["O"] = {"y"}]
  /\ live' = live \cup {"O"}
  /\ Finish("F", {<<"O", 1>>})
  /\ UNCHANGED <<retired, fence, seen, started, refused>>

Commit(w) == IF w = "J" THEN CommitJoin ELSE IF w = "B" THEN CommitBind ELSE CommitFound

\* A write that finds its revision moved, the id taken, or the fence raised
\* answers Conflict, Refused or Unavailable and commits nothing.
Refuse(w) ==
  /\ pc[w] = "commit"
  /\ ~ENABLED Commit(w)
  /\ pc' = [pc EXCEPT ![w] = "done"]
  /\ lock' = IF lock = w THEN "none" ELSE lock
  /\ refused' = refused \cup {w}
  /\ UNCHANGED <<rev, people, live, audit, fence, seen, started, retired, stale>>

\* The connection drops before the commit: the transaction rolls back.
Drop(w) ==
  /\ pc[w] \in {"read", "commit"}
  /\ pc' = [pc EXCEPT ![w] = "done"]
  /\ lock' = IF lock = w THEN "none" ELSE lock
  /\ UNCHANGED <<rev, people, live, audit, fence, seen, started, retired, stale, refused>>

\* Without the audit in the transaction, the entry is a second write that can
\* be lost.
WriteAudit(w) ==
  /\ pc[w] = "audit"
  /\ audit' = audit \cup {<<i, rev[i]>> : i \in {j \in Ids : j \in live}}
  /\ pc' = [pc EXCEPT ![w] = "done"]
  /\ UNCHANGED <<rev, people, live, lock, fence, seen, started, retired, stale, refused>>

LoseAudit(w) ==
  /\ pc[w] = "audit"
  /\ pc' = [pc EXCEPT ![w] = "done"]
  /\ UNCHANGED <<rev, people, live, audit, lock, fence, seen, started, retired, stale, refused>>

\* A newer replica raises the fence. A writer holds the fence row from its
\* start to its commit, so the raise waits for every open write.
Depose ==
  /\ fence = 1
  /\ FenceHeld => \A w \in Writers : pc[w] \notin {"read", "commit"}
  /\ fence' = 2
  /\ UNCHANGED <<rev, people, live, audit, lock, pc, seen, started, retired, stale, refused>>

Next ==
  \/ Depose
  \/ \E w \in Writers :
       Begin(w) \/ Read(w) \/ Refuse(w) \/ Drop(w) \/ WriteAudit(w) \/ LoseAudit(w)
  \/ CommitJoin \/ CommitBind \/ CommitFound

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ rev \in [Ids -> 0..3]
  /\ live \subseteq Ids
  /\ lock \in Writers \cup {"none"}
  /\ pc \in [Writers -> {"idle", "read", "commit", "audit", "done"}]

\* Nobody bound into O is lost when O is retired into S.
NoLostPerson == ("O" \in retired /\ "O" \notin live) => {"x1", "x2"} \cap people["O"] \subseteq people["S"]

\* Every current revision carries its audit entry once no writer is between
\* its commit and its entry.
AuditComplete ==
  (\A w \in Writers : pc[w] # "audit") => \A i \in live : <<i, rev[i]>> \in audit

\* A replica that lost the fence never commits.
DeposedNeverCommits == ~stale

\* A retired id never holds a record again.
NoIdReuse == "O" \in retired => "O" \notin live

WitnessJoinAfterBind == ~("O" \in retired /\ "x2" \in people["S"])
WitnessFoundAfterRetire == ~("F" \in refused /\ "O" \in retired /\ fence = 1)
Witness == TRUE
================================================================================
