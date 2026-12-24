---- MODULE DirectoryPaging ----------------------------------------------------
\* Enterprise layer, E5 (ENT-5): enterprise.searchPeople reads the view its
\* organization's gateway holds, a page at a time, while new views keep
\* arriving.
\*
\* The authority owns which people an organization's view may hold
\* (view_for): its own members, members of Joined Listed organizations, and
\* people it already shares with. The gateway's view cache owns the one view
\* it holds and applies only a newer one. A search is pages of PageSize rows
\* in key order; the answer's cursor is the key of the last row, and the next
\* page starts strictly after it in whatever view is held then.
\*
\* Person 1 is a member of the caller's organization; people 2 and 3 can be
\* members of a sibling organization, which the sibling can hide; person 3 is
\* someone the caller's organization shares with, so the view keeps them
\* while the sibling is Hidden.
EXTENDS Integers, Sequences, FiniteSets, TLC

CONSTANTS People, PageSize, MaxRev

\* Design choices; a negative control is one edit.
CursorIsKey == TRUE   \* FALSE: the cursor counts the rows already sent
StrictlyAfter == TRUE \* FALSE: the next page starts at the cursor's key, not after it
ReadHeldView == TRUE  \* FALSE: a page lists every person, not only the view's
ApplyNewer == TRUE    \* FALSE: the cache applies a view that arrives late

Own == {1}
Needed == {3}

VARIABLES
  listed,    \* the sibling's rule is Listed          owner: the sibling organization (via the authority)
  sibling,   \* the sibling's members                 owner: the sibling organization (via the authority)
  rev,       \* the enterprise revision                owner: the authority
  wire,      \* views on their way: <<rev, people>>    owner: the network
  heldRev,   \* revision of the held view              owner: the gateway's view cache
  held,      \* people the held view holds             owner: the gateway's view cache
  phase,     \* "idle", "paging", "done"               owner: the client
  cursor,    \* the answer's cursor: a key, or rows sent so far  owner: the client
  seen,      \* rows the client received, in order     owner: the client
  stable,    \* ghost: people every view held since the search started held
  leaked,    \* ghost: a page sent someone the held view did not hold
  topRev     \* ghost: highest revision the cache ever applied

vars == <<listed, sibling, rev, wire, heldRev, held, phase, cursor, seen,
          stable, leaked, topRev>>

Sent(isListed, members) ==
  Own \cup (IF isListed THEN members ELSE members \cap Needed)

Sorted(s) ==
  LET pick[rest \in SUBSET People] ==
        IF rest = {} THEN <<>>
        ELSE LET m == CHOOSE x \in rest : \A y \in rest : x <= y
             IN <<m>> \o pick[rest \ {m}]
  IN pick[s]

Range(sq) == {sq[i] : i \in 1..Len(sq)}

Flip(s, p) == IF p \in s THEN s \ {p} ELSE s \cup {p}

Head2(sq, n) == SubSeq(sq, 1, IF Len(sq) < n THEN Len(sq) ELSE n)

Init ==
  /\ listed = TRUE /\ sibling = {2, 3} /\ rev = 1
  /\ wire = {} /\ heldRev = 1 /\ held = Sent(TRUE, {2, 3})
  /\ phase = "idle" /\ cursor = 0 /\ seen = <<>>
  /\ stable = {} /\ leaked = FALSE /\ topRev = 1

Emit(l, s) ==
  /\ rev < MaxRev
  /\ rev' = rev + 1
  /\ wire' = wire \cup {<<rev + 1, Sent(l, s)>>}

Hide ==
  /\ listed' = ~listed
  /\ Emit(~listed, sibling)
  /\ UNCHANGED <<sibling, heldRev, held, phase, cursor, seen, stable, leaked, topRev>>

Move ==
  \E p \in {2, 3} :
    /\ sibling' = Flip(sibling, p)
    /\ Emit(listed, Flip(sibling, p))
    /\ UNCHANGED <<listed, heldRev, held, phase, cursor, seen, stable, leaked, topRev>>

Deliver ==
  \E v \in wire :
    /\ wire' = wire \ {v}
    /\ IF v[1] > heldRev \/ ~ApplyNewer
         THEN /\ heldRev' = v[1] /\ held' = v[2]
              /\ topRev' = IF v[1] > topRev THEN v[1] ELSE topRev
              /\ stable' = IF phase = "paging" THEN stable \cap v[2] ELSE stable
         ELSE UNCHANGED <<heldRev, held, topRev, stable>>
    /\ UNCHANGED <<listed, sibling, rev, phase, cursor, seen, leaked>>

Start ==
  /\ phase \in {"idle", "done"}
  /\ phase' = "paging" /\ cursor' = 0 /\ seen' = <<>> /\ stable' = held
  /\ UNCHANGED <<listed, sibling, rev, wire, heldRev, held, leaked, topRev>>

Page ==
  /\ phase = "paging"
  /\ LET pool == IF ReadHeldView THEN held ELSE People
         order == Sorted(pool)
         rest == IF CursorIsKey
                   THEN Sorted({p \in pool : p > cursor \/ (~StrictlyAfter /\ p = cursor)})
                   ELSE SubSeq(order, cursor + 1, Len(order))
         rows == Head2(rest, PageSize)
     IN /\ seen' = seen \o rows
        /\ leaked' = (leaked \/ ~(Range(rows) \subseteq held))
        /\ cursor' = IF CursorIsKey
                       THEN IF rows = <<>> THEN cursor ELSE rows[Len(rows)]
                       ELSE cursor + Len(rows)
        /\ phase' = IF Len(rest) <= PageSize THEN "done" ELSE "paging"
  /\ UNCHANGED <<listed, sibling, rev, wire, heldRev, held, stable, topRev>>

Next == Hide \/ Move \/ Deliver \/ Start \/ Page

Spec == Init /\ [][Next]_vars

StateBound == Len(seen) <= Cardinality(People) + 1

TypeOK ==
  /\ listed \in BOOLEAN /\ sibling \subseteq {2, 3}
  /\ rev \in 1..MaxRev /\ heldRev \in 1..MaxRev /\ held \subseteq People
  /\ phase \in {"idle", "paging", "done"}

\* No person comes back on a later page of the same search.
NoDuplicate ==
  \A i, j \in 1..Len(seen) : i # j => seen[i] # seen[j]

\* A page lists only people the view held at that moment held.
OnlyHeldPeople == ~leaked

\* The cache never goes back to an older view, so a hidden sibling's people
\* never come back from a view that arrived late.
NeverBack == heldRev = topRev

\* A finished search found everyone every view during it held.
FoundEveryStablePerson ==
  phase = "done" => stable \subseteq Range(seen)

\* Witnesses (each must be breakable).
NoChangedFinish ==
  ~(phase = "done" /\ Len(seen) >= 2 /\ heldRev > 1)
NoHiddenSearch ==
  ~(phase = "done" /\ ~listed /\ heldRev = rev /\ Range(seen) = {1, 3})
Witness == TRUE

==============================================================================
