---------------- MODULE GroupRegistry ----------------
EXTENDS Naturals, FiniteSets
\* Finite safety abstraction of one organization's group registry as
\* nessa-auth's local registry implements it. Every admin change names the
\* registry revision it was made from and is checked against the whole
\* registry under the admission write fence before it is saved. G2 owns a
\* channel, which the fenced ownership read reports. Admin "a" makes the
\* changes; "p" is another member. Disabling a membership is a registry change
\* that does not go through the group routes.

Groups == {"root", "g1", "g2", "g3"}
People == {"p", "a"}
Admin == "a"
MaxDepth == 3
MaxRev == 2
Editors == {1, 2}
None == "none"
NoBase == MaxRev + 1
Owned == "g2"

VARIABLES parent, status, members, active, rev, base, lost

vars == <<parent, status, members, active, rev, base, lost>>

Live == {g \in Groups : status[g] = "live"}

RECURSIVE Up(_, _, _)
Up(par, g, n) == IF n = 0 \/ par[g] = None THEN {g} ELSE {g} \cup Up(par, par[g], n - 1)

Chain(par, g) == Up(par, g, Cardinality(Groups))
Rooted(par, g) == "root" \in Chain(par, g)
Shallow(par, g) == Cardinality(Chain(par, g)) <= MaxDepth

\* closure(organization, principal): direct groups, their ancestors and the
\* root, read from one revision. A disabled membership has none.
Closure(x) ==
  IF x \notin active THEN {}
  ELSE {"root"} \cup UNION {Chain(parent, g) : g \in {h \in Live : x \in members[h]}}

\* The whole-registry check every change passes before it is saved.
Valid(par, st) ==
  LET live == {g \in Groups : st[g] = "live"} IN
    /\ st["root"] = "live" /\ par["root"] = None
    /\ \A g \in live \ {"root"} : par[g] \in live
    /\ \A g \in live : Rooted(par, g)
    /\ \A g \in live : Shallow(par, g)

Init ==
  /\ parent = [g \in Groups |-> IF g = "root" THEN None ELSE IF g = "g2" THEN "g1" ELSE "root"]
  /\ status = [g \in Groups |-> IF g = "g3" THEN "none" ELSE "live"]
  /\ members = [g \in Groups |-> IF g = "g1" THEN {"p"} ELSE {}]
  /\ active = People
  /\ rev = 0
  /\ base = [e \in Editors |-> NoBase]
  /\ lost = FALSE

\* An editor reads the registry revision its change will name.
BeginEdit(e) ==
  /\ base[e] = NoBase
  /\ base' = [base EXCEPT ![e] = rev]
  /\ UNCHANGED <<parent, status, members, active, rev, lost>>

\* The fenced commit: a stale base is revision_conflict and changes nothing.
Commit(e, par, st, mem) ==
  /\ base[e] # NoBase
  /\ base' = [base EXCEPT ![e] = NoBase]
  /\ rev < MaxRev
  /\ IF base[e] = rev
       THEN /\ Valid(par, st)
            /\ rev' = rev + 1
            /\ parent' = par /\ status' = st /\ members' = mem
            \* An edit applied over a revision it never read is a lost edit.
            /\ lost' = (lost \/ base[e] # rev)
       ELSE /\ UNCHANGED <<parent, status, members, rev>>
            /\ lost' = lost
  /\ UNCHANGED active

CreateGroup(e, g, np) ==
  /\ status[g] = "none" /\ np \in Live
  /\ Commit(e, [parent EXCEPT ![g] = np], [status EXCEPT ![g] = "live"], members)

MoveGroup(e, g, np) ==
  /\ g # "root" /\ g \in Live /\ np # g /\ parent[g] # np
  /\ Commit(e, [parent EXCEPT ![g] = np], status, members)

DeleteGroup(e, g) ==
  /\ g # "root" /\ g \in Live
  /\ g # Owned
  /\ \A h \in Live : parent[h] # g
  /\ Commit(e, parent, [status EXCEPT ![g] = "deleted"], [members EXCEPT ![g] = {}])

AddMember(e, x, g) ==
  /\ g \in Live /\ x \in active /\ x \notin members[g]
  /\ x # Admin
  /\ Commit(e, parent, status, [members EXCEPT ![g] = @ \cup {x}])

RemoveMember(e, x, g) ==
  /\ g \in Live /\ x \in members[g]
  /\ x # Admin
  /\ Commit(e, parent, status, [members EXCEPT ![g] = @ \ {x}])

\* The edit was refused (conflict or a broken rule): nothing changes.
Abandon(e) ==
  /\ base[e] # NoBase
  /\ base' = [base EXCEPT ![e] = NoBase]
  /\ UNCHANGED <<parent, status, members, active, rev, lost>>

DisableMembership(x) ==
  /\ x \in active /\ x # Admin
  /\ rev < MaxRev /\ rev' = rev + 1
  /\ active' = active \ {x}
  /\ UNCHANGED <<parent, status, members, base, lost>>

Next ==
  \/ \E e \in Editors :
       \/ BeginEdit(e)
       \/ Abandon(e)
       \/ \E g \in Groups, np \in Groups : CreateGroup(e, g, np) \/ MoveGroup(e, g, np)
       \/ \E g \in Groups : DeleteGroup(e, g)
       \/ \E x \in People, g \in Groups : AddMember(e, x, g) \/ RemoveMember(e, x, g)
  \/ \E x \in People : DisableMembership(x)

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ parent \in [Groups -> Groups \cup {None}]
  /\ status \in [Groups -> {"none", "live", "deleted"}]
  /\ members \in [Groups -> SUBSET People]
  /\ active \subseteq People
  /\ rev \in 0..MaxRev
  /\ base \in [Editors -> 0..NoBase]
  /\ lost \in BOOLEAN

RootAlways ==
  /\ status["root"] = "live" /\ parent["root"] = None
  /\ \A x \in active : "root" \in Closure(x)
Acyclic == \A g \in Live : Rooted(parent, g)
DepthCapped == \A g \in Live : Shallow(parent, g)
ParentLive == \A g \in Live \ {"root"} : parent[g] \in Live
OwnedByLiveOwner == Owned \in Live
NoSelfMembership == \A g \in Groups : Admin \notin members[g]
MembersOnlyInLiveGroups == \A g \in Groups : status[g] # "live" => members[g] = {}
ClosureHoldsAncestors ==
  \A x \in People : \A g \in Closure(x) : parent[g] = None \/ parent[g] \in Closure(x)
DisabledHasNoClosure == \A x \in People \ active : Closure(x) = {}
NoLostEdit == ~lost
=============================================================================
