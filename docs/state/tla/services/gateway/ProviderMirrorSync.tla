---- MODULE ProviderMirrorSync ----
EXTENDS Naturals, Sequences, FiniteSets, TLC

CONSTANTS Handles, Addresses, MaxLog, MaxVersion

None == "none"

VARIABLES upstream, log, version, cursor, mirrors, mints, inflight, following, scanning
vars == <<upstream, log, version, cursor, mirrors, mints, inflight, following, scanning>>

Empty == [h \in Handles |-> [known |-> FALSE, address |-> None]]

Nowhere == [h \in Handles |-> None]

Occupied(a) == \E h \in Handles: upstream[h] = a

Init ==
  /\ upstream = [h \in Handles |-> None]
  /\ log = <<>>
  /\ version = 1
  /\ cursor = 0
  /\ mirrors = Empty
  /\ mints = [h \in Handles |-> 0]
  /\ inflight = {}
  /\ following = TRUE
  /\ scanning = FALSE

Record(h, a) ==
  /\ Len(log) < MaxLog
  /\ upstream' = [upstream EXCEPT ![h] = a]
  /\ log' = Append(log, [handle |-> h, address |-> a])
  /\ UNCHANGED <<version, cursor, mirrors, mints, inflight, following, scanning>>

Put ==
  \E h \in Handles, a \in Addresses:
    /\ upstream[h] # a
    /\ ~Occupied(a)
    /\ Record(h, a)

Remove ==
  \E h \in Handles:
    /\ upstream[h] # None
    /\ Record(h, None)

FetchChange ==
  /\ following /\ ~scanning /\ inflight = {}
  /\ cursor < Len(log)
  /\ inflight' = {[kind |-> "change", version |-> version, base |-> cursor, snap |-> Nowhere]}
  /\ UNCHANGED <<upstream, log, version, cursor, mirrors, mints, following, scanning>>

FetchScan ==
  /\ following /\ scanning /\ \A q \in inflight: q.kind = "change"
  /\ inflight' = inflight \cup {[kind |-> "scan", version |-> version, base |-> Len(log), snap |-> upstream]}
  /\ UNCHANGED <<upstream, log, version, cursor, mirrors, mints, following, scanning>>

Apply(m, c) ==
  IF c.address = None
    THEN [m EXCEPT ![c.handle].address = None]
    ELSE [m EXCEPT ![c.handle] = [known |-> TRUE, address |-> c.address]]

Swap(m, snap) ==
  [h \in Handles |->
     IF snap[h] # None THEN [known |-> TRUE, address |-> snap[h]]
     ELSE IF m[h].known THEN [m[h] EXCEPT !.address = None]
     ELSE m[h]]

Current(p) ==
  /\ p.version = version
  /\ IF p.kind = "change" THEN ~scanning /\ p.base = cursor ELSE scanning

Commit ==
  \E p \in inflight:
    /\ inflight' = inflight \ {p}
    /\ IF Current(p)
         THEN IF p.kind = "change"
                THEN LET c == log[p.base + 1] IN
                     /\ mirrors' = Apply(mirrors, c)
                     /\ mints' = IF c.address # None /\ ~mirrors[c.handle].known
                                   THEN [mints EXCEPT ![c.handle] = @ + 1]
                                   ELSE mints
                     /\ cursor' = p.base + 1
                     /\ UNCHANGED scanning
                ELSE /\ mirrors' = Swap(mirrors, p.snap)
                     /\ mints' = [h \in Handles |->
                                   IF p.snap[h] # None /\ ~mirrors[h].known
                                     THEN mints[h] + 1 ELSE mints[h]]
                     /\ cursor' = p.base
                     /\ scanning' = FALSE
         ELSE UNCHANGED <<cursor, mirrors, mints, scanning>>
    /\ UNCHANGED <<upstream, log, version, following>>

CursorExpired ==
  /\ following /\ ~scanning /\ version < MaxVersion
  /\ version' = version + 1
  /\ scanning' = TRUE
  /\ UNCHANGED <<upstream, log, cursor, mirrors, mints, inflight, following>>

Release ==
  /\ following /\ version < MaxVersion
  /\ following' = FALSE
  /\ scanning' = FALSE
  /\ version' = version + 1
  /\ UNCHANGED <<upstream, log, cursor, mirrors, mints, inflight>>

Select ==
  /\ ~following /\ version < MaxVersion
  /\ following' = TRUE
  /\ scanning' = TRUE
  /\ version' = version + 1
  /\ UNCHANGED <<upstream, log, cursor, mirrors, mints, inflight>>

Restart ==
  /\ inflight # {}
  /\ inflight' = {}
  /\ UNCHANGED <<upstream, log, version, cursor, mirrors, mints, following, scanning>>

Next == Put \/ Remove \/ FetchChange \/ FetchScan \/ Commit \/ CursorExpired
        \/ Release \/ Select \/ Restart

Spec == Init /\ [][Next]_vars

Symmetric == Permutations(Handles) \cup Permutations(Addresses)

Active(m) == {h \in Handles: m[h].address # None}

TypeOK ==
  /\ cursor \in 0..MaxLog
  /\ version \in 1..MaxVersion

CaughtUpMatchesUpstream ==
  (following /\ ~scanning /\ cursor = Len(log)) =>
    \A h \in Handles: mirrors[h].address = upstream[h]

CursorNeverAhead == cursor <= Len(log)

IdsAreStable == \A h \in Handles: mints[h] <= 1

KnownKeepsItsId == \A h \in Handles: mirrors[h].known => mints[h] = 1

ActiveAddressesUnique ==
  \A h1, h2 \in Active(mirrors): mirrors[h1].address = mirrors[h2].address => h1 = h2

RemovalOnlyFromEvidence ==
  \A h \in Handles:
    (mirrors[h].known /\ mirrors[h].address = None) =>
      \E n \in 1..Len(log): log[n].handle = h /\ log[n].address = None

====
