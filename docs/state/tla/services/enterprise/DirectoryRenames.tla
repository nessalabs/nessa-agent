---- MODULE DirectoryRenames --------------------------------------------------
\* Enterprise layer, E5 (ENT-5): enterprise.searchPeople a page at a time while
\* people are renamed. The sort key is (name, person id), and an enterprise
\* admin can change a name, which moves the person's key. The authority owns
\* each person's name and stamps the person's record with the revision of the
\* change that last touched it; hiding and listing an organization again
\* changes which people a view holds but not their stamps.
\*
\* The gateway cannot know a person's old name, so a search keeps the revision
\* of the view its first page was read from in every cursor it answers, and a
\* later page is refused (the client starts again) when the held view is
\* older than that or holds a person stamped after it.
\*
\* Views apply as soon as they are made: late and reordered views are
\* DirectoryPaging's subject. Only the sibling's people are renamed here (the
\* caller's own member has no way to leave the view and come back), changes
\* happen only while a search is paging (a change before the first page is
\* just the view it starts from), and a finished search is not run again, to
\* keep the model small. Person 1 is a member of the caller's
\* organization; people 2 and 3 belong to a sibling that can hide, and person
\* 3 is shared with, so the view keeps them while the sibling is Hidden.
EXTENDS Integers, Sequences, FiniteSets

CONSTANTS People, PageSize, MaxRev, Names

\* Design choices; a negative control is one edit.
RefuseChanged == TRUE \* FALSE: a page after a rename reads on from the cursor
KeepSearchRev == TRUE \* FALSE: each cursor carries the revision of its own page's view

Own == {1}
Needed == {3}

VARIABLES
  listed,    \* the sibling's rule is Listed          owner: the sibling organization (via the authority)
  rev,       \* the revision of the held view          owner: the authority
  name,      \* each person's name                     owner: the authority
  changed,   \* revision that last changed each person owner: the authority
  phase,     \* "idle", "paging", "done", "refused"    owner: the client
  cursor,    \* rank of the last row sent              owner: the client
  cursorRev, \* revision kept in the cursor            owner: the client
  sent,      \* people the client received            owner: the client
  twice,     \* ghost: a page sent someone already sent
  stable     \* ghost: people every view since the search started held

vars == <<listed, rev, name, changed, phase, cursor, cursorRev, sent, twice, stable>>

Held == Own \cup (IF listed THEN People \ Own ELSE Needed)

Rank(p) == name[p] * 10 + p

Sorted(s) ==
  LET pick[rest \in SUBSET People] ==
        IF rest = {} THEN <<>>
        ELSE LET m == CHOOSE x \in rest : \A y \in rest : Rank(x) <= Rank(y)
             IN <<m>> \o pick[rest \ {m}]
  IN pick[s]

Head2(sq, n) == SubSeq(sq, 1, IF Len(sq) < n THEN Len(sq) ELSE n)

FirstName == [p \in People |-> IF p = 2 THEN 1 ELSE 2]

Init ==
  /\ listed = TRUE /\ rev = 1
  /\ name = FirstName /\ changed = [p \in People |-> 1]
  /\ phase = "idle" /\ cursor = 0 /\ cursorRev = 0 /\ sent = {} /\ twice = FALSE
  /\ stable = {}

Client == <<phase, cursor, cursorRev, sent, twice>>

Narrow(nextHeld) ==
  stable' = IF phase = "paging" THEN stable \cap nextHeld ELSE stable

Hide ==
  /\ phase = "paging"
  /\ rev < MaxRev
  /\ rev' = rev + 1
  /\ listed' = ~listed
  /\ Narrow(Own \cup (IF ~listed THEN People \ Own ELSE Needed))
  /\ UNCHANGED <<name, changed>> /\ UNCHANGED Client

Rename ==
  /\ phase = "paging"
  /\ rev < MaxRev
  /\ \E p \in People \ Own : \E n \in Names \ {name[p]} :
       /\ name' = [name EXCEPT ![p] = n]
       /\ changed' = [changed EXCEPT ![p] = rev + 1]
  /\ rev' = rev + 1
  /\ Narrow(Held)
  /\ UNCHANGED listed /\ UNCHANGED Client

Start ==
  /\ phase \in {"idle", "refused"}
  /\ phase' = "paging" /\ cursor' = 0 /\ cursorRev' = 0 /\ sent' = {} /\ twice' = FALSE
  /\ stable' = Held
  /\ UNCHANGED <<listed, rev, name, changed>>

Stale ==
  /\ cursorRev # 0
  /\ \/ rev < cursorRev
     \/ \E p \in Held : changed[p] > cursorRev

Page ==
  /\ phase = "paging"
  /\ IF RefuseChanged /\ Stale
       THEN /\ phase' = "refused"
            /\ UNCHANGED <<cursor, cursorRev, sent, twice>>
       ELSE
         LET rest == Sorted({p \in Held : Rank(p) > cursor})
             rows == Head2(rest, PageSize)
         IN /\ sent' = sent \cup {rows[i] : i \in 1..Len(rows)}
            /\ twice' = (twice \/ \E i \in 1..Len(rows) : rows[i] \in sent)
            /\ cursor' = IF rows = <<>> THEN cursor ELSE Rank(rows[Len(rows)])
            /\ cursorRev' = IF KeepSearchRev /\ cursorRev # 0 THEN cursorRev ELSE rev
            /\ phase' = IF Len(rest) <= PageSize THEN "done" ELSE "paging"
  /\ UNCHANGED <<listed, rev, name, changed, stable>>

Next == Hide \/ Rename \/ Start \/ Page

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ listed \in BOOLEAN /\ rev \in 1..MaxRev
  /\ name \in [People -> Names] /\ changed \in [People -> 1..MaxRev]
  /\ phase \in {"idle", "paging", "done", "refused"}

\* No person comes back on a later page of the same search, whatever names
\* they had on each page.
NoDuplicate == ~twice

\* A finished search found everyone every view during it held.
FoundEveryStablePerson ==
  phase = "done" => stable \subseteq sent

\* Witnesses (each must be breakable).
NoRefusal == phase # "refused"
NoRenamedFinish ==
  ~(phase = "done" /\ Cardinality(sent) = 3 /\ \E p \in People : changed[p] > 1)
Witness == TRUE

==============================================================================
