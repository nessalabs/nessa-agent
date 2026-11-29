---- MODULE IssueTree ----
\* Which issue an issue is part of, and whether a new top-level issue may
\* open in a project, as the issues store decides them. Two people's
\* windows (or a person and a lead thread) write at once. Each write is two
\* steps, as the code runs it: the service checks, then the store writes in
\* one transaction. A check made in the service is only good for the moment
\* it was made, so the store checks again inside the transaction.
EXTENDS Naturals, FiniteSets
CONSTANTS Items, Writers
VARIABLES parent, tracked, pending, stray
vars == <<parent, tracked, pending, stray>>

None == "none"
\* At most this many levels above an issue: 8 in the product, 1 here.
MaxDepth == 1
Idle == <<"idle">>

RECURSIVE Up(_, _)
Up(i, n) == IF n = 0 \/ i = None \/ parent[i] = None THEN {} ELSE {parent[i]} \cup Up(parent[i], n - 1)
Ancestors(i) == Up(i, Cardinality(Items))
Depth(i) == Cardinality(Ancestors(i))
\* How many levels hang below an issue.
Height(i) == LET below == {j \in Items : i \in Ancestors(j)}
             IN IF below = {} THEN 0
                ELSE CHOOSE h \in {Depth(j) - Depth(i) : j \in below} :
                       \A j \in below : Depth(j) - Depth(i) <= h

\* Putting `i` under `p` closes no loop, and nothing under `i` ends up too deep.
Fits(i, p) == p = None \/ (p # i /\ i \notin Ancestors(p) /\ Depth(p) + 1 + Height(i) <= MaxDepth)

\* A new issue may be top-level only while the project takes its issues
\* from Nessa; under a parent it must not be too deep.
MayOpen(p) == IF p = None THEN ~tracked ELSE Depth(p) + 1 <= MaxDepth

Init ==
    /\ parent = [i \in Items |-> None]
    /\ tracked = FALSE
    /\ pending = [w \in Writers |-> Idle]
    /\ stray = FALSE

\* The service checks a parent change and sends it to the store.
AskParent(w, i, p) ==
    /\ pending[w] = Idle /\ parent[i] # p /\ Fits(i, p)
    /\ pending' = [pending EXCEPT ![w] = <<"parent", i, p>>]
    /\ UNCHANGED <<parent, tracked, stray>>

\* The service checks a new issue (or a split's child) and sends it.
AskOpen(w, p) ==
    /\ pending[w] = Idle /\ MayOpen(p)
    /\ pending' = [pending EXCEPT ![w] = <<"open", p>>]
    /\ UNCHANGED <<parent, tracked, stray>>

\* The store's transaction checks again against what is committed.
StoreTakes(op) == IF op[1] = "parent" THEN Fits(op[2], op[3]) ELSE MayOpen(op[2])

Commit(w) ==
    /\ pending[w] # Idle
    /\ LET op == pending[w] IN
       IF StoreTakes(op)
       THEN /\ parent' = IF op[1] = "parent" THEN [parent EXCEPT ![op[2]] = op[3]] ELSE parent
            /\ stray' = (stray \/ (op[1] = "open" /\ op[2] = None /\ tracked))
       ELSE UNCHANGED <<parent, stray>>
    /\ pending' = [pending EXCEPT ![w] = Idle]
    /\ UNCHANGED tracked

\* The person points the project at a GitHub repository.
SetSource ==
    /\ ~tracked /\ tracked' = TRUE
    /\ UNCHANGED <<parent, pending, stray>>

Next ==
    \/ \E w \in Writers :
        \/ Commit(w)
        \/ AskOpen(w, None)
        \/ \E i, p \in Items : AskParent(w, i, p)
    \/ SetSource

Spec == Init /\ [][Next]_vars

NoLoop == \A i \in Items : i \notin Ancestors(i)
NotTooDeep == \A i \in Items : Depth(i) <= MaxDepth
\* No top-level Nessa issue opened while the project took its issues from GitHub.
TopLevelIsMirror == ~stray
====
