---- MODULE ProviderScopes ----
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS Scopes, Handles, Items, MaxClock, MaxEpoch

None == "none"
Addr == [scope: Scopes, item: Items]
Nowhere == [scope |-> None, item |-> None]
NoSnap == [h \in Handles |-> None]
Idle == [kind |-> "idle", epoch |-> 0, base |-> 0, upto |-> 0, snap |-> NoSnap]

VARIABLES upstream, stamp, clock, epoch, cursor, scanning, inflight, mirrors, mints
vars == <<upstream, stamp, clock, epoch, cursor, scanning, inflight, mirrors, mints>>
gateway == <<epoch, cursor, scanning, inflight, mirrors, mints>>

Init ==
  /\ upstream = [h \in Handles |-> Nowhere]
  /\ stamp = [h \in Handles |-> 0]
  /\ clock = 0
  /\ epoch = [s \in Scopes |-> 1]
  /\ cursor = [s \in Scopes |-> 0]
  /\ scanning = [s \in Scopes |-> TRUE]
  /\ inflight = [s \in Scopes |-> Idle]
  /\ mirrors = [h \in Handles |-> [known |-> FALSE, open |-> FALSE, at |-> Nowhere]]
  /\ mints = [h \in Handles |-> 0]

Taken(a) == \E h \in Handles: upstream[h] = a

\* Upstream, as GitHub serves it. Every change to an issue moves its update
\* time forward. A listing of a repository shows the issues in it now; an
\* issue that was deleted, or transferred out, simply stops being listed, so
\* nothing in the old repository's listing says it left.
Touch(h, a) ==
  /\ clock < MaxClock
  /\ clock' = clock + 1
  /\ upstream' = [upstream EXCEPT ![h] = a]
  /\ stamp' = [stamp EXCEPT ![h] = clock + 1]

Put ==
  \E h \in Handles, a \in Addr:
    /\ ~Taken(a)
    /\ Touch(h, a)
    /\ UNCHANGED gateway

Delete ==
  \E h \in Handles:
    /\ upstream[h] # Nowhere
    /\ Touch(h, Nowhere)
    /\ UNCHANGED gateway

\* The provider: a change page lists the scope's issues updated after the
\* cursor, as they are when it is read; a full scan lists them all. Both end
\* at the time they were read.
In(s, h) == upstream[h] # Nowhere /\ upstream[h].scope = s

FetchChange(s) ==
  /\ ~scanning[s] /\ inflight[s] = Idle
  /\ inflight' = [inflight EXCEPT ![s] =
       [kind |-> "change", epoch |-> epoch[s], base |-> cursor[s], upto |-> clock,
        snap |-> [h \in Handles |-> IF In(s, h) /\ stamp[h] > cursor[s] THEN upstream[h].item ELSE None]]]
  /\ UNCHANGED <<upstream, stamp, clock, epoch, cursor, scanning, mirrors, mints>>

FetchScan(s) ==
  /\ scanning[s] /\ inflight[s] = Idle
  /\ inflight' = [inflight EXCEPT ![s] =
       [kind |-> "scan", epoch |-> epoch[s], base |-> cursor[s], upto |-> clock,
        snap |-> [h \in Handles |-> IF In(s, h) THEN upstream[h].item ELSE None]]]
  /\ UNCHANGED <<upstream, stamp, clock, epoch, cursor, scanning, mirrors, mints>>

\* The gateway commits a page only at the cursor and epoch it was read from.
\* A put moves the handle's mirror, whatever scope it was in, and the scope it
\* left is scanned again: that scope's listing never says the issue left, and
\* a page read before a transfer can land after it. A full scan that did not
\* list a handle closes it only if its mirror is in that scope.
OpenIn(h, s) == mirrors[h].open /\ mirrors[h].at.scope = s

Commit(s) ==
  LET p == inflight[s] IN
  /\ p # Idle
  /\ inflight' = [inflight EXCEPT ![s] = Idle]
  /\ IF p.epoch = epoch[s] /\ p.base = cursor[s] /\ (p.kind = "scan") = scanning[s]
       THEN LET puts == {h \in Handles: p.snap[h] # None}
                gone == IF p.kind = "scan" THEN {h \in Handles \ puts: OpenIn(h, s)} ELSE {}
                left == {mirrors[h].at.scope: h \in {g \in puts: mirrors[g].open /\ ~OpenIn(g, s)}}
            IN
            /\ \A t \in left: epoch[t] < MaxEpoch
            /\ mirrors' = [h \in Handles |->
                 IF h \in puts THEN [known |-> TRUE, open |-> TRUE, at |-> [scope |-> s, item |-> p.snap[h]]]
                 ELSE IF h \in gone THEN [mirrors[h] EXCEPT !.open = FALSE]
                 ELSE mirrors[h]]
            /\ mints' = [h \in Handles |-> IF h \in puts /\ ~mirrors[h].known THEN mints[h] + 1 ELSE mints[h]]
            /\ cursor' = [cursor EXCEPT ![s] = p.upto]
            /\ scanning' = [t \in Scopes |-> IF t = s THEN FALSE ELSE scanning[t] \/ t \in left]
            /\ epoch' = [t \in Scopes |-> IF t \in left THEN epoch[t] + 1 ELSE epoch[t]]
       ELSE UNCHANGED <<mirrors, mints, cursor, scanning, epoch>>
  /\ UNCHANGED <<upstream, stamp, clock>>

Restart ==
  /\ \E s \in Scopes: inflight[s] # Idle
  /\ inflight' = [s \in Scopes |-> Idle]
  /\ UNCHANGED <<upstream, stamp, clock, epoch, cursor, scanning, mirrors, mints>>

Next == Put \/ Delete \/ Restart
        \/ \E s \in Scopes: FetchChange(s) \/ FetchScan(s) \/ Commit(s)

Spec == Init /\ [][Next]_vars

Symmetric == Permutations(Scopes) \cup Permutations(Handles) \cup Permutations(Items)

Shown(h) == IF mirrors[h].open THEN mirrors[h].at ELSE Nowhere

\* Nothing a scope's next page would list, and no scan due.
CaughtUp == \A s \in Scopes: ~scanning[s] /\ \A h \in Handles: In(s, h) => stamp[h] <= cursor[s]

\* Once caught up, every issue is shown where it is. The one exception is an
\* issue deleted upstream with nothing to say so, which stays until the next
\* full scan of its scope.
CaughtUpMatchesUpstream ==
  CaughtUp => \A h \in Handles: Shown(h) = upstream[h] \/ upstream[h] = Nowhere

IdsAreStable == \A h \in Handles: mints[h] <= 1

KnownKeepsItsId == \A h \in Handles: mirrors[h].known => mints[h] = 1

OpenAddressesUnique ==
  \A g, h \in Handles: (mirrors[g].open /\ mirrors[h].open /\ mirrors[g].at = mirrors[h].at) => g = h

====
