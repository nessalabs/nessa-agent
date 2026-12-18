---- MODULE DirectoryPaging ----------------------------------------------------
\* Enterprise layer, E5 (ENT-5): directory.search reads the view its
\* organization's gateway holds, a page at a time, while new views keep
\* arriving.
\*
\* The authority owns which people an organization's view may hold
\* (view_for): its own members, members of Joined Listed organizations, and
\* people it already shares with. It also owns each person's name, which an
\* enterprise admin can change; a change stamps the person's record with the
\* revision that made it. The gateway's view cache owns the one view it holds
\* and applies only a newer one. A search is pages of PageSize rows in key
\* order (name, then person id); the answer's cursor is the last row's key and
\* the revision of the view the page was read from. The next page starts
\* strictly after that key in whatever view is held then, unless that view is
\* older than the cursor's or holds a person whose record changed after the
\* cursor's revision: then the page is refused and the client starts again.
\*
\* Person 1 is a member of the caller's organization; people 2 and 3 can be
\* members of a sibling organization, which the sibling can hide; person 3 is
\* someone the caller's organization shares with, so the view keeps them
\* while the sibling is Hidden. A key is Rank(name, person).
EXTENDS Integers, Sequences, FiniteSets, TLC

CONSTANTS People, PageSize, MaxRev, Names

\* Design choices; a negative control is one edit.
CursorIsKey == TRUE   \* FALSE: the cursor counts the rows already sent
StrictlyAfter == TRUE \* FALSE: the next page starts at the cursor's key, not after it
ReadHeldView == TRUE  \* FALSE: a page lists every person, not only the view's
ApplyNewer == TRUE    \* FALSE: the cache applies a view that arrives late
RefuseChanged == TRUE \* FALSE: a page after a rename reads on from the old cursor

Own == {1}
Needed == {3}

VARIABLES
  listed,    \* the sibling's rule is Listed          owner: the sibling organization (via the authority)
  sibling,   \* the sibling's members                 owner: the sibling organization (via the authority)
  rev,       \* the enterprise revision                owner: the authority
  name,      \* each person's name                     owner: the authority
  changed,   \* revision that last changed each person owner: the authority
  wire,      \* views on their way                     owner: the network
  heldRev,   \* revision of the held view              owner: the gateway's view cache
  held,      \* people the held view holds             owner: the gateway's view cache
  heldName,  \* names in the held view                 owner: the gateway's view cache
  heldChanged, \* changed stamps in the held view      owner: the gateway's view cache
  phase,     \* "idle", "paging", "done", "refused"    owner: the client
  cursor,    \* the answer's cursor: a key, or rows sent so far  owner: the client
  cursorRev, \* revision the cursor was read from      owner: the client
  seen,      \* rows the client received, in order     owner: the client
  stable,    \* ghost: people every view held since the search started held
  leaked,    \* ghost: a page sent someone the held view did not hold
  topRev     \* ghost: highest revision the cache ever applied

vars == <<listed, sibling, rev, name, changed, wire, heldRev, held, heldName,
          heldChanged, phase, cursor, cursorRev, seen, stable, leaked, topRev>>

Rank(n, p) == n * 10 + p

Sent(isListed, members) ==
  Own \cup (IF isListed THEN members ELSE members \cap Needed)

Sorted(s, nm) ==
  LET pick[rest \in SUBSET People] ==
        IF rest = {} THEN <<>>
        ELSE LET m == CHOOSE x \in rest :
                        \A y \in rest : Rank(nm[x], x) <= Rank(nm[y], y)
             IN <<m>> \o pick[rest \ {m}]
  IN pick[s]

Range(sq) == {sq[i] : i \in 1..Len(sq)}

Flip(s, p) == IF p \in s THEN s \ {p} ELSE s \cup {p}

Head2(sq, n) == SubSeq(sq, 1, IF Len(sq) < n THEN Len(sq) ELSE n)

FirstName == [p \in People |-> IF p = 1 THEN 1 ELSE 2]

Init ==
  /\ listed = TRUE /\ sibling = {2, 3} /\ rev = 1
  /\ name = FirstName /\ changed = [p \in People |-> 1]
  /\ wire = {} /\ heldRev = 1 /\ held = Sent(TRUE, {2, 3})
  /\ heldName = FirstName /\ heldChanged = [p \in People |-> 1]
  /\ phase = "idle" /\ cursor = 0 /\ cursorRev = 0 /\ seen = <<>>
  /\ stable = {} /\ leaked = FALSE /\ topRev = 1

Emit(l, s, nm, ch) ==
  /\ rev < MaxRev
  /\ rev' = rev + 1
  /\ wire' = wire \cup {[rev |-> rev + 1, people |-> Sent(l, s), name |-> nm, changed |-> ch]}

Client == <<phase, cursor, cursorRev, seen, leaked>>
Cache == <<heldRev, held, heldName, heldChanged, stable, topRev>>

Hide ==
  /\ listed' = ~listed
  /\ Emit(~listed, sibling, name, changed)
  /\ UNCHANGED <<sibling, name, changed>> /\ UNCHANGED Cache /\ UNCHANGED Client

Move ==
  \E p \in {2, 3} :
    /\ sibling' = Flip(sibling, p)
    /\ Emit(listed, Flip(sibling, p), name, changed)
    /\ UNCHANGED <<listed, name, changed>> /\ UNCHANGED Cache /\ UNCHANGED Client

Rename ==
  \E p \in People : \E n \in Names \ {name[p]} :
    /\ name' = [name EXCEPT ![p] = n]
    /\ changed' = [changed EXCEPT ![p] = rev + 1]
    /\ Emit(listed, sibling, name', changed')
    /\ UNCHANGED <<listed, sibling>> /\ UNCHANGED Cache /\ UNCHANGED Client

Deliver ==
  \E v \in wire :
    /\ wire' = wire \ {v}
    /\ IF v.rev > heldRev \/ ~ApplyNewer
         THEN /\ heldRev' = v.rev /\ held' = v.people
              /\ heldName' = v.name /\ heldChanged' = v.changed
              /\ topRev' = IF v.rev > topRev THEN v.rev ELSE topRev
              /\ stable' = IF phase = "paging" THEN stable \cap v.people ELSE stable
         ELSE UNCHANGED Cache
    /\ UNCHANGED <<listed, sibling, rev, name, changed>> /\ UNCHANGED Client

Start ==
  /\ phase \in {"idle", "done", "refused"}
  /\ phase' = "paging" /\ cursor' = 0 /\ cursorRev' = 0 /\ seen' = <<>>
  /\ stable' = held
  /\ UNCHANGED <<listed, sibling, rev, name, changed, wire, heldRev, held,
                 heldName, heldChanged, leaked, topRev>>

Stale ==
  /\ cursorRev # 0
  /\ \/ heldRev < cursorRev
     \/ \E p \in held : heldChanged[p] > cursorRev

Page ==
  /\ phase = "paging"
  /\ IF RefuseChanged /\ Stale
       THEN /\ phase' = "refused"
            /\ UNCHANGED <<cursor, cursorRev, seen, leaked>>
       ELSE
         LET pool == IF ReadHeldView THEN held ELSE People
             order == Sorted(pool, heldName)
             rest == IF CursorIsKey
                       THEN Sorted({p \in pool : Rank(heldName[p], p) > cursor
                                     \/ (~StrictlyAfter /\ Rank(heldName[p], p) = cursor)},
                                   heldName)
                       ELSE SubSeq(order, cursor + 1, Len(order))
             rows == Head2(rest, PageSize)
             last == rows[Len(rows)]
         IN /\ seen' = seen \o rows
            /\ leaked' = (leaked \/ ~(Range(rows) \subseteq held))
            /\ cursor' = IF CursorIsKey
                           THEN IF rows = <<>> THEN cursor ELSE Rank(heldName[last], last)
                           ELSE cursor + Len(rows)
            /\ cursorRev' = heldRev
            /\ phase' = IF Len(rest) <= PageSize THEN "done" ELSE "paging"
  /\ UNCHANGED <<listed, sibling, rev, name, changed, wire, heldRev, held,
                 heldName, heldChanged, stable, topRev>>

Next == Hide \/ Move \/ Rename \/ Deliver \/ Start \/ Page

Spec == Init /\ [][Next]_vars

StateBound == Len(seen) <= Cardinality(People) + 1

TypeOK ==
  /\ listed \in BOOLEAN /\ sibling \subseteq {2, 3}
  /\ rev \in 1..MaxRev /\ heldRev \in 1..MaxRev /\ held \subseteq People
  /\ name \in [People -> Names] /\ heldName \in [People -> Names]
  /\ phase \in {"idle", "paging", "done", "refused"}

\* No person comes back on a later page of the same search.
NoDuplicate ==
  \A i, j \in 1..Len(seen) : i # j => seen[i] # seen[j]

\* A page lists only people the view held at that moment held.
OnlyHeldPeople == ~leaked

\* The cache never goes back to an older view, so a hidden sibling's people
\* never come back from a view that arrived late.
NeverBack == heldRev = topRev

\* A finished search found everyone every view during it held, under
\* whatever names they had.
FoundEveryStablePerson ==
  phase = "done" => stable \subseteq Range(seen)

\* Witnesses (each must be breakable).
NoChangedFinish ==
  ~(phase = "done" /\ Len(seen) >= 2 /\ heldRev > 1)
NoHiddenSearch ==
  ~(phase = "done" /\ ~listed /\ heldRev = rev /\ Range(seen) = {1, 3})
NoRefusal == phase # "refused"
NoRenamedFinish ==
  ~(phase = "done" /\ Len(seen) = 3 /\ \E p \in People : heldChanged[p] > 1)
Witness == TRUE

==============================================================================
