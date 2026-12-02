---------------- MODULE GroupRegistry ----------------
EXTENDS Naturals, FiniteSets
\* Finite safety abstraction of one organization's group registry: structure
\* checks, owned-group deletes, admin self-membership and concurrent edits.
\* G2 owns a channel. Every change bumps the registry revision.

Groups == {"root", "g1", "g2", "g3"}
MaxDepth == 3
MaxRev == 2
Edits == {1, 2}
None == "none"
NoEdit == MaxRev + 1
Owned == "g2"
Admin == "a"

VARIABLES parent, live, inG3, rev, pending, lastApplied, lost

vars == <<parent, live, inG3, rev, pending, lastApplied, lost>>

RECURSIVE Up(_, _, _)
Up(par, g, n) == IF n = 0 \/ par[g] = None THEN {g} ELSE {g} \cup Up(par, par[g], n - 1)

Chain(par, g) == Up(par, g, Cardinality(Groups))
Rooted(par, g) == "root" \in Chain(par, g)
Shallow(par, g) == Cardinality(Chain(par, g)) <= MaxDepth

Init ==
  /\ parent = [g \in Groups |-> IF g = "root" THEN None ELSE IF g = "g2" THEN "g1" ELSE "root"]
  /\ live = Groups
  /\ inG3 = {}
  /\ rev = 0
  /\ pending = [e \in Edits |-> NoEdit]
  /\ lastApplied = NoEdit
  /\ lost = FALSE

Edit == <<pending, lastApplied, lost>>

AddMember(x) ==
  /\ "g3" \in live /\ x \notin inG3
  /\ x # Admin
  /\ rev < MaxRev /\ rev' = rev + 1
  /\ inG3' = inG3 \cup {x}
  /\ UNCHANGED <<parent, live, Edit>>

MoveGroup(g, np) ==
  /\ g # "root" /\ g \in live /\ np \in live /\ np # g /\ parent[g] # np
  /\ LET par == [parent EXCEPT ![g] = np] IN
       /\ \A h \in live : Rooted(par, h)
       /\ \A h \in live : Shallow(par, h)
       /\ rev < MaxRev /\ rev' = rev + 1
       /\ parent' = par
  /\ UNCHANGED <<live, inG3, Edit>>

DeleteGroup(g) ==
  /\ g # "root" /\ g \in live
  /\ g # Owned
  /\ \A h \in live : parent[h] # g
  /\ rev < MaxRev /\ rev' = rev + 1
  /\ live' = live \ {g}
  /\ UNCHANGED <<parent, inG3, Edit>>

BeginEdit(e) ==
  /\ pending[e] = NoEdit
  /\ pending' = [pending EXCEPT ![e] = rev]
  /\ UNCHANGED <<parent, live, inG3, rev, lastApplied, lost>>

CommitEdit(e) ==
  /\ pending[e] # NoEdit
  /\ pending' = [pending EXCEPT ![e] = NoEdit]
  /\ IF pending[e] = rev /\ rev < MaxRev
       THEN /\ rev' = rev + 1
            /\ lost' = (lost \/ (lastApplied # NoEdit /\ pending[e] <= lastApplied))
            /\ lastApplied' = pending[e]
       ELSE UNCHANGED <<rev, lost, lastApplied>>
  /\ UNCHANGED <<parent, live, inG3>>

Next ==
  \/ \E x \in {"p", Admin} : AddMember(x)
  \/ \E g \in Groups, np \in Groups : MoveGroup(g, np)
  \/ \E g \in Groups : DeleteGroup(g)
  \/ \E e \in Edits : BeginEdit(e) \/ CommitEdit(e)

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ parent \in [Groups -> Groups \cup {None}]
  /\ live \subseteq Groups
  /\ inG3 \subseteq {"p", Admin}
  /\ rev \in 0..MaxRev
  /\ pending \in [Edits -> 0..NoEdit] /\ lastApplied \in 0..NoEdit
  /\ lost \in BOOLEAN

RootAlways == "root" \in live /\ parent["root"] = None
Acyclic == \A g \in live : Rooted(parent, g)
DepthCapped == \A g \in live : Shallow(parent, g)
OwnedByLiveOwner == Owned \in live
NoSelfMembership == Admin \notin inG3
NoLostEdit == ~lost
=============================================================================
