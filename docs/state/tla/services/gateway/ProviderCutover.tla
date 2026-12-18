---- MODULE ProviderCutover ----
EXTENDS Naturals, FiniteSets, TLC

\* The switch of a project's GitHub source to the built-in GitHub provider
\* (registration `github`, one scope per repository).
\*
\* Before the switch the project kept legacy mirrors, each naming its GitHub
\* issue by address: repository and number (`legacyAt`). GitHub never gives a
\* number in a repository to another issue, so an address names one issue
\* for good, though the issue can leave it. The switch turns every legacy
\* mirror into a pending adoption at its address in the same transaction and
\* starts a full scan of every scope. The first put at a pending address
\* takes that issue's id instead of minting one; a scope's full scan, at its
\* final commit, closes the pending adoptions in that scope it did not claim.
\*
\* After the switch an item can move to another repository of the same
\* registration (a GitHub transfer). GitHub gives the moved issue a new node
\* id and a new number. The provider keeps the item's first handle
\* (`KeepHandle`), so the put in the new scope is a move of a known handle
\* and the item keeps its issue. Moving out of the registration is a removal.
\*
\* Pages are fetched and commit later; a page commits only while its scope's
\* epoch is the one it was fetched under, so a page from before a rescan is
\* dropped.
\*
\* Negative controls (scripts/state-docs/probes/provider-cutover.mjs):
\* KeepHandle = FALSE (a move mints a new handle),
\* AdoptAnywhere = TRUE (a put adopts any pending issue of its scope,
\* whatever the number), CloseEarly = TRUE (a scan's final commit closes the
\* pending adoptions of every scope, not only its own), ReleasePending =
\* FALSE (losing access to a scope withdraws its links but leaves its pending
\* adoptions showing).
\*
\* Access to a scope can be revoked after the switch (`Revoke`). The scope's
\* shared mirrors are withdrawn and its pending adoptions close in the same
\* step, since no scan of that scope can ever finish to close them.
CONSTANTS Items, Scopes, Legacy, MaxMoves, None

\* The design as built. The probes flip each one.
KeepHandle == TRUE
AdoptAnywhere == FALSE
CloseEarly == FALSE
ReleasePending == TRUE
Nums == 1..(Cardinality(Items) + MaxMoves)
Handles == Items \X (0..MaxMoves)
Addr == Scopes \X Nums

VARIABLES addr, gen, moves, next, legacyAt, cut, pending, links, mints,
          idOf, scanning, epoch, inflight, dirty, owed, closed, broken, revoked
vars == <<addr, gen, moves, next, legacyAt, cut, pending, links, mints,
          idOf, scanning, epoch, inflight, dirty, owed, closed, broken, revoked>>

ScopeOf(a) == IF a = None THEN None ELSE a[1]
HandleOf(i) == IF KeepHandle THEN <<i, 0>> ELSE <<i, gen[i]>>
\* Every item starts with its own number; numbers are never reused.
\* Items start spread over the scopes, so one scope's scan and another's
\* adoptions both occur.
Start == CHOOSE f \in [Items -> Scopes]: \A s \in Scopes: \E i \in Items: f[i] = s
Index == CHOOSE f \in [Items -> 1..Cardinality(Items)]: \A x, y \in Items: x # y => f[x] # f[y]
Adopted(i) == \E k \in Handles: links[k].issue = i

Init ==
  /\ addr = [i \in Items |-> <<Start[i], Index[i]>>]
  /\ next = [x \in Scopes |-> Cardinality(Items) + 1]
  /\ legacyAt = [i \in Items |-> IF i \in Legacy THEN addr[i] ELSE None]
  /\ gen = [i \in Items |-> 0]
  /\ moves = 0
  /\ cut = FALSE
  /\ pending = [a \in Addr |-> None]
  /\ links = [k \in Handles |-> [issue |-> None, at |-> None, shared |-> FALSE]]
  /\ mints = 0
  /\ idOf = [i \in Items |-> None]
  /\ scanning = [s \in Scopes |-> FALSE]
  /\ epoch = [s \in Scopes |-> 0]
  /\ inflight = {}
  /\ dirty = [i \in Items |-> FALSE]
  /\ owed = [s \in Scopes |-> FALSE]
  /\ closed = {}
  /\ broken = [i \in Items |-> FALSE]
  /\ revoked = {}

Gateway == <<cut, pending, links, mints, idOf, scanning, epoch, inflight, closed, revoked>>

\* GitHub transfers item i to scope s: a new node id and the next number
\* there. The scope it left logs nothing, so the provider owes it a scan. An
\* item that leaves its legacy address before its adoption committed can no
\* longer be matched to its legacy mirror (`broken`).
Move ==
  \E i \in Items, s \in Scopes:
    /\ addr[i] # None /\ addr[i][1] # s /\ moves < MaxMoves
    /\ addr' = [addr EXCEPT ![i] = <<s, next[s]>>]
    /\ next' = [next EXCEPT ![s] = @ + 1]
    /\ gen' = [gen EXCEPT ![i] = @ + 1]
    /\ moves' = moves + 1
    /\ dirty' = [dirty EXCEPT ![i] = TRUE]
    /\ owed' = [owed EXCEPT ![addr[i][1]] = TRUE]
    /\ broken' = [broken EXCEPT ![i] = @ \/ (i \in Legacy /\ ~Adopted(i))]
    /\ UNCHANGED <<legacyAt>>
    /\ UNCHANGED Gateway

\* Item i is deleted, or transferred out of the registration. Moves and
\* leaves share one bound (`MaxMoves`).
Leave ==
  \E i \in Items:
    /\ addr[i] # None /\ moves < MaxMoves
    /\ addr' = [addr EXCEPT ![i] = None]
    /\ moves' = moves + 1
    /\ owed' = [owed EXCEPT ![addr[i][1]] = TRUE]
    /\ dirty' = [dirty EXCEPT ![i] = FALSE]
    /\ UNCHANGED <<gen, next, legacyAt, broken>>
    /\ UNCHANGED Gateway

\* One transaction: every legacy mirror becomes a pending adoption at its
\* address, and every scope starts a full scan under a new epoch.
Cutover ==
  /\ ~cut
  /\ cut' = TRUE
  /\ pending' = [a \in Addr |->
                   IF \E i \in Legacy: legacyAt[i] = a
                     THEN CHOOSE i \in Legacy: legacyAt[i] = a ELSE None]
  /\ scanning' = [s \in Scopes |-> TRUE]
  /\ epoch' = [s \in Scopes |-> epoch[s] + 1]
  /\ UNCHANGED <<addr, gen, moves, next, legacyAt, links, mints, idOf, inflight, dirty,
                 owed, closed, broken, revoked>>

FetchScan ==
  \E s \in Scopes:
    /\ cut /\ scanning[s] /\ s \notin revoked
    /\ ~\E p \in inflight: p.scope = s /\ p.kind = "scan"
    /\ inflight' = inflight \cup
         {[kind |-> "scan", scope |-> s, epoch |-> epoch[s],
           puts |-> {<<i, HandleOf(i), addr[i]>> : i \in {j \in Items: ScopeOf(addr[j]) = s}}]}
    /\ owed' = [owed EXCEPT ![s] = FALSE]
    /\ UNCHANGED <<addr, gen, moves, next, legacyAt, cut, pending, links, mints, idOf,
                   scanning, epoch, dirty, closed, broken, revoked>>

\* A change page puts one item at its address now.
FetchChange ==
  \E i \in Items:
    /\ cut /\ addr[i] # None /\ dirty[i]
    /\ LET s == addr[i][1] IN
       /\ ~scanning[s] /\ s \notin revoked
       /\ ~\E p \in inflight: p.scope = s
       /\ inflight' = inflight \cup
            {[kind |-> "change", scope |-> s, epoch |-> epoch[s],
              puts |-> {<<i, HandleOf(i), addr[i]>>}]}
    /\ UNCHANGED <<addr, gen, moves, next, legacyAt, cut, pending, links, mints, idOf,
                   scanning, epoch, dirty, owed, closed, broken, revoked>>

\* The provider answers cursorExpired for a scope it owes a scan.
Owed ==
  \E s \in Scopes:
    /\ cut /\ owed[s] /\ ~scanning[s] /\ s \notin revoked
    /\ scanning' = [scanning EXCEPT ![s] = TRUE]
    /\ epoch' = [epoch EXCEPT ![s] = @ + 1]
    /\ UNCHANGED <<addr, gen, moves, next, legacyAt, cut, pending, links, mints, idOf,
                   inflight, dirty, owed, closed, broken, revoked>>

\* Which pending issue a put at address a adopts.
Claim(a) ==
  IF pending[a] # None THEN a
  ELSE IF AdoptAnywhere /\ \E b \in Addr: b[1] = a[1] /\ pending[b] # None
    THEN CHOOSE b \in Addr: b[1] = a[1] /\ pending[b] # None
  ELSE None

Current(p) ==
  /\ p.scope \notin revoked
  /\ p.epoch = epoch[p.scope]
  /\ IF p.kind = "scan" THEN scanning[p.scope] ELSE ~scanning[p.scope]

\* Pages here put at most one item per handle, and two puts in one scan
\* never claim the same address (addresses are distinct).
Commit ==
  \E p \in inflight:
    /\ inflight' = inflight \ {p}
    /\ IF ~Current(p)
         THEN UNCHANGED <<pending, links, mints, idOf, scanning, epoch, closed>>
         ELSE
           LET s == p.scope
               put == CHOOSE x \in p.puts: TRUE
               single == p.kind = "change"
               k == put[2]
               i == put[1]
               a == put[3]
               known == links[k].issue # None
               from == links[k].at
               claim == Claim(a)
               issue == IF known THEN links[k].issue
                        ELSE IF claim # None THEN pending[claim]
                        ELSE <<None, mints + 1>>
               listed == {x[2] : x \in p.puts}
               scanned == {x[1] : x \in p.puts}
               closing == {b \in Addr: pending[b] # None /\ (CloseEarly \/ b[1] = s)
                                       /\ ~\E x \in p.puts: x[3] = b}
           IN IF single
                THEN
                  /\ links' = [links EXCEPT ![k] = [issue |-> issue, at |-> s, shared |-> TRUE]]
                  /\ mints' = IF ~known /\ claim = None THEN mints + 1 ELSE mints
                  /\ pending' = IF ~known /\ claim # None
                                  THEN [pending EXCEPT ![claim] = None] ELSE pending
                  /\ idOf' = IF idOf[i] = None THEN [idOf EXCEPT ![i] = issue] ELSE idOf
                  \* A known handle put here from another scope: that scope
                  \* is scanned again under a new epoch (provider-scopes rule 1).
                  /\ IF known /\ from # None /\ from # s /\ from \notin revoked
                       THEN /\ scanning' = [scanning EXCEPT ![from] = TRUE]
                            /\ epoch' = [epoch EXCEPT ![from] = @ + 1]
                       ELSE UNCHANGED <<scanning, epoch>>
                  /\ UNCHANGED closed
                ELSE
                  \* A scan: put every listed item, close what it did not list.
                  LET claims == [x \in p.puts |->
                                   IF links[x[2]].issue # None THEN None ELSE Claim(x[3])]
                      fresh == {x \in p.puts: links[x[2]].issue = None /\ claims[x] = None}
                      order == CHOOSE f \in [fresh -> 1..Cardinality(fresh)]:
                                 \A x, y \in fresh: x # y => f[x] # f[y]
                      idFor(x) == IF links[x[2]].issue # None THEN links[x[2]].issue
                                  ELSE IF claims[x] # None THEN pending[claims[x]]
                                  ELSE <<None, mints + order[x]>>
                      claimed == {claims[x] : x \in p.puts} \ {None}
                  IN
                  /\ links' = [h \in Handles |->
                                 IF \E x \in p.puts: x[2] = h
                                   THEN LET x == CHOOSE y \in p.puts: y[2] = h
                                        IN [issue |-> idFor(x), at |-> s, shared |-> TRUE]
                                 ELSE IF links[h].at = s /\ links[h].shared
                                   THEN [links[h] EXCEPT !.shared = FALSE]
                                 ELSE links[h]]
                  /\ mints' = mints + Cardinality(fresh)
                  /\ pending' = [b \in Addr |->
                                   IF b \in claimed \/ b \in closing THEN None ELSE pending[b]]
                  /\ closed' = closed \cup {pending[b] : b \in closing \ claimed}
                  /\ idOf' = [j \in Items |->
                                IF idOf[j] = None /\ \E x \in p.puts: x[1] = j
                                  THEN idFor(CHOOSE x \in p.puts: x[1] = j)
                                  ELSE idOf[j]]
                  /\ LET left == {links[x[2]].at : x \in {y \in p.puts:
                                    links[y[2]].issue # None /\ links[y[2]].at \notin {None, s}}} \ revoked
                     IN /\ scanning' = [x \in Scopes |->
                                          IF x \in left THEN TRUE
                                          ELSE IF x = s THEN FALSE ELSE scanning[x]]
                        /\ epoch' = [x \in Scopes |-> IF x \in left THEN epoch[x] + 1 ELSE epoch[x]]
    /\ dirty' = [j \in Items |->
                   IF Current(p) /\ \E x \in p.puts: x[1] = j /\ x[3] = addr[j]
                     THEN FALSE ELSE dirty[j]]
    /\ UNCHANGED <<addr, gen, moves, next, legacyAt, cut, owed, broken, revoked>>

\* The provider answers `revoked` for scope s and the gateway confirms its own
\* sign-in still holds: the scope leaves the set, its shared mirrors are
\* withdrawn and its pending adoptions close in the same transaction.
Revoke ==
  \E s \in Scopes:
    /\ cut /\ s \notin revoked
    /\ revoked' = revoked \cup {s}
    /\ links' = [h \in Handles |->
                   IF links[h].at = s /\ links[h].shared
                     THEN [links[h] EXCEPT !.shared = FALSE] ELSE links[h]]
    /\ LET gone == {b \in Addr: b[1] = s /\ pending[b] # None} IN
       /\ pending' = IF ReleasePending
                       THEN [b \in Addr |-> IF b \in gone THEN None ELSE pending[b]]
                       ELSE pending
       /\ closed' = IF ReleasePending THEN closed \cup {pending[b] : b \in gone} ELSE closed
    /\ scanning' = [scanning EXCEPT ![s] = FALSE]
    /\ epoch' = [epoch EXCEPT ![s] = @ + 1]
    /\ UNCHANGED <<addr, gen, moves, next, legacyAt, cut, mints, idOf, inflight, dirty,
                   owed, broken>>

Next == Move \/ Leave \/ Cutover \/ FetchScan \/ FetchChange \/ Owed \/ Commit \/ Revoke

Spec == Init /\ [][Next]_vars

\* ---- Rules ----

TypeOK ==
  /\ moves \in 0..MaxMoves
  /\ \A k \in Handles: links[k].shared => links[k].issue # None /\ links[k].at # None

\* A legacy issue is only ever adopted by the item it was the mirror of.
AdoptOnlyOwn ==
  \A k \in Handles: links[k].issue \in Legacy => links[k].issue = k[1]

\* An item keeps one issue id for good: at its adoption or first mint, and
\* across moves between the registration's scopes.
IdsKeptAcrossMoves ==
  \A k \in Handles: links[k].issue # None => links[k].issue = idOf[k[1]]

\* A legacy item still at its legacy address when it is first seen keeps its
\* legacy issue id.
LegacyIdsKept ==
  \A i \in Legacy: (~broken[i] /\ idOf[i] # None) => idOf[i] = i

\* A pending adoption closes only once a full scan of its own scope finished
\* without the item at its legacy address, or access to that scope was
\* revoked, and a closed legacy issue is never linked again.
ClosedOnlyOnEvidence ==
  \A i \in closed: (addr[i] # legacyAt[i] \/ legacyAt[i][1] \in revoked) /\ ~Adopted(i)

\* Nothing of a revoked scope stays shown: no shared mirror, no pending
\* adoption still reading as the GitHub issue it was.
RevokedShowsNothing ==
  \A s \in revoked:
    /\ \A b \in Addr: b[1] = s => pending[b] = None
    /\ ~\E h \in Handles: links[h].shared /\ links[h].at = s

OneMirrorPerIssue ==
  \A k1, k2 \in Handles:
    (links[k1].shared /\ links[k2].shared /\ links[k1].issue = links[k2].issue) => k1 = k2

\* Once everything is fetched and committed, the board is GitHub: one shared
\* mirror per item, where the item is, and no adoption left pending.
CaughtUp ==
  /\ cut /\ inflight = {}
  /\ \A s \in Scopes \ revoked: ~scanning[s] /\ ~owed[s]
  /\ \A i \in Items: ScopeOf(addr[i]) \notin revoked => ~dirty[i]

CaughtUpMatchesGithub ==
  CaughtUp =>
    /\ \A a \in Addr: pending[a] = None
    /\ \A i \in Items:
         IF addr[i] = None \/ addr[i][1] \in revoked
           THEN ~\E k \in Handles: k[1] = i /\ links[k].shared
           ELSE \E k \in Handles: k[1] = i /\ links[k].shared /\ links[k].at = addr[i][1]

====
