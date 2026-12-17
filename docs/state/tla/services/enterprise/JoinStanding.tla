---- MODULE JoinStanding -------------------------------------------------------
\* Enterprise layer, E2: a join never undoes a standing decision. An
\* organization alone in its enterprise of one prepares an acceptance listing
\* its people, then joins a served enterprise that already knows the same
\* people. Between the acceptance and the join, an admin of either enterprise
\* may suspend, restore or remove a person; Removed is final. The store reads
\* who holds the organization at commit, with each person's standing there,
\* and refuses the join while any listed person is less restricted in the
\* destination than in the enterprise of one.
EXTENDS Integers, FiniteSets, TLC

CONSTANTS People, None

\* Design choices; a negative control is one edit.
HolderCarriesStanding == TRUE   \* FALSE: the holder answer carries only person ids
CheckAtCommit == TRUE           \* FALSE: standings are compared as of the acceptance

VARIABLES
  sOne,     \* [People -> standing] in the enterprise of one   owner: its store
  sDest,    \* [People -> standing] in the destination         owner: its store
  prepared, \* None or the enterprise of one's standings as the acceptance was made
  joined,   \* the join committed                              owner: the destination's store
  oneAt,    \* ghost: the enterprise of one's standings at the join
  destAt    \* ghost: the destination's standings at the join

vars == <<sOne, sDest, prepared, joined, oneAt, destAt>>

Standings == {"Active", "Suspended", "Removed"}
Rank(s) == CASE s = "Active" -> 0 [] s = "Suspended" -> 1 [] s = "Removed" -> 2

Init ==
  /\ sOne = [p \in People |-> "Active"]
  /\ sDest = [p \in People |-> "Active"]
  /\ prepared = None
  /\ joined = FALSE
  /\ oneAt = None
  /\ destAt = None

\* An admin of the enterprise of one changes a standing while it still holds
\* the organization.
SetOne(p, s) ==
  /\ ~joined
  /\ sOne[p] # "Removed" /\ s # sOne[p]
  /\ sOne' = [sOne EXCEPT ![p] = s]
  /\ UNCHANGED <<sDest, prepared, joined, oneAt, destAt>>

\* An enterprise admin of the destination changes a standing.
SetDest(p, s) ==
  /\ sDest[p] # "Removed" /\ s # sDest[p]
  /\ sDest' = [sDest EXCEPT ![p] = s]
  /\ UNCHANGED <<sOne, prepared, joined, oneAt, destAt>>

\* The organization's admin signs an acceptance listing its people.
Prepare ==
  /\ prepared = None /\ ~joined
  /\ prepared' = sOne
  /\ UNCHANGED <<sOne, sDest, joined, oneAt, destAt>>

Compared == IF CheckAtCommit THEN sOne ELSE prepared

Relaxes == \E p \in People : Rank(sDest[p]) < Rank(Compared[p])

\* The store commits the join, retiring the enterprise of one.
Join ==
  /\ prepared # None /\ ~joined
  /\ ~(HolderCarriesStanding /\ Relaxes)
  /\ joined' = TRUE
  /\ oneAt' = sOne
  /\ destAt' = sDest
  /\ UNCHANGED <<sOne, sDest, prepared>>

\* ---- rules ----

\* At the join, every person is at least as restricted in the destination as
\* the enterprise of one held them.
JoinKeepsStanding ==
  joined => \A p \in People : Rank(destAt[p]) >= Rank(oneAt[p])

TypeOK ==
  /\ sOne \in [People -> Standings] /\ sDest \in [People -> Standings]
  /\ prepared = None \/ prepared \in [People -> Standings]
  /\ joined \in BOOLEAN
  /\ oneAt = None \/ oneAt \in [People -> Standings]
  /\ destAt = None \/ destAt \in [People -> Standings]

Healthy == JoinKeepsStanding

Next ==
  /\ Healthy
  /\ \/ \E p \in People, s \in Standings : SetOne(p, s) \/ SetDest(p, s)
     \/ Prepare \/ Join

Spec == Init /\ [][Next]_vars

\* Witnesses (each must be breakable).
NoJoin == ~joined
NoRefusalThenJoin ==
  ~(joined /\ \E p \in People : oneAt[p] # "Active")
NoRemovedJoins == ~(joined /\ \E p \in People : oneAt[p] = "Removed")
NoStricterDest ==
  ~(joined /\ \E p \in People : Rank(destAt[p]) > Rank(oneAt[p]))

Witness == TRUE
=============================================================================
