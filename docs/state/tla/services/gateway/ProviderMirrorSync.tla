---- MODULE ProviderMirrorSync ----
EXTENDS Naturals, Sequences, FiniteSets, TLC

CONSTANTS Handles, Addresses, MaxLog, MaxVersion

None == "none"
Replay == "replay"

VARIABLES upstream, log, version, cursor, mirrors, mints, inflight, following, base
vars == <<upstream, log, version, cursor, mirrors, mints, inflight, following, base>>


Occupied(a) == \E h \in Handles: upstream[h] = a

Init ==
  /\ upstream = [h \in Handles |-> None]
  /\ log = <<>>
  /\ version = 1
  /\ cursor = 0
  /\ mirrors = [h \in Handles |-> [known |-> FALSE, address |-> None]]
  /\ mints = [h \in Handles |-> 0]
  /\ inflight = {}
  /\ following = TRUE
  /\ base = [h \in Handles |-> [known |-> FALSE, address |-> None]]

Record(h, a) ==
  /\ Len(log) < MaxLog
  /\ upstream' = [upstream EXCEPT ![h] = a]
  /\ log' = Append(log, [handle |-> h, address |-> a])

Put ==
  \E h \in Handles, a \in Addresses:
    /\ upstream[h] # a
    /\ ~Occupied(a)
    /\ Record(h, a)
    /\ UNCHANGED <<version, cursor, mirrors, mints, inflight, following, base>>

Remove ==
  \E h \in Handles:
    /\ upstream[h] # None
    /\ Record(h, None)
    /\ UNCHANGED <<version, cursor, mirrors, mints, inflight, following, base>>

Fetch ==
  /\ following
  /\ cursor < Len(log)
  /\ Cardinality(inflight) < 2
  /\ inflight' = inflight \cup
       {[version |-> version, base |-> cursor, change |-> log[cursor + 1]]}
  /\ UNCHANGED <<upstream, log, version, cursor, mirrors, mints, following, base>>

Apply(m, c) ==
  IF c.address = None
    THEN [m EXCEPT ![c.handle].address = None]
    ELSE [m EXCEPT ![c.handle] = [known |-> TRUE, address |-> c.address]]

Commit ==
  \E p \in inflight:
    /\ inflight' = inflight \ {p}
    /\ IF p.version = version /\ p.base = cursor
         THEN /\ mirrors' = Apply(mirrors, p.change)
              /\ mints' = IF p.change.address # None /\ ~mirrors[p.change.handle].known
                            THEN [mints EXCEPT ![p.change.handle] = @ + 1]
                            ELSE mints
              /\ cursor' = p.base + 1
         ELSE UNCHANGED <<mirrors, mints, cursor>>
    /\ UNCHANGED <<upstream, log, version, following, base>>

Unaddressed(m) == [h \in Handles |-> [m[h] EXCEPT !.address = IF @ = None THEN None ELSE Replay]]

Release ==
  /\ following /\ version < MaxVersion
  /\ following' = FALSE
  /\ version' = version + 1
  /\ base' = mirrors
  /\ UNCHANGED <<upstream, log, cursor, mirrors, mints, inflight>>

Select ==
  /\ ~following /\ version < MaxVersion
  /\ following' = TRUE
  /\ version' = version + 1
  /\ cursor' = 0
  /\ base' = Unaddressed(mirrors)
  /\ mirrors' = Unaddressed(mirrors)
  /\ UNCHANGED <<upstream, log, mints, inflight>>

Restart ==
  /\ inflight # {}
  /\ inflight' = {}
  /\ UNCHANGED <<upstream, log, version, cursor, mirrors, mints, following, base>>

Active(m) == {h \in Handles: m[h].address \notin {None, Replay}}

Next == Put \/ Remove \/ Fetch \/ Commit \/ Release \/ Select \/ Restart

Spec == Init /\ [][Next]_vars

Symmetric == Permutations(Handles) \cup Permutations(Addresses)

RECURSIVE Fold(_, _)
Fold(m, n) == IF n = 0 THEN m ELSE Apply(Fold(m, n - 1), log[n])

Empty == [h \in Handles |-> [known |-> FALSE, address |-> None]]

TypeOK ==
  /\ cursor \in 0..MaxLog
  /\ version \in 1..MaxVersion

SavedIsLogPrefix == mirrors = IF following THEN Fold(base, cursor) ELSE base

CursorNeverAhead == cursor <= Len(log)

IdsAreStable == \A h \in Handles: mints[h] <= 1

KnownKeepsItsId == \A h \in Handles: mirrors[h].known => mints[h] = 1

ActiveAddressesUnique ==
  \A h1, h2 \in Active(mirrors): mirrors[h1].address = mirrors[h2].address => h1 = h2

RemovalOnlyFromEvidence ==
  \A h \in Handles:
    (mirrors[h].known /\ mirrors[h].address = None) =>
      \E n \in 1..Len(log): log[n].handle = h /\ log[n].address = None

ReplayEndsWithTheLog ==
  (following /\ cursor = Len(log)) => \A h \in Handles: mirrors[h].address # Replay



====
