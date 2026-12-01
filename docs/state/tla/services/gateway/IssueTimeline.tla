---- MODULE IssueTimeline ----
\* How a reader pages through a list that keeps changing: an issue's
\* timeline read newest first with `before`, and followed with `after`,
\* and an owner's issues read the same way by their change number. Each
\* item carries the number of its last write. A timeline entry is written
\* once; an issue is stamped again by every change to it. One write may
\* change two issues (a split changes the parent and opens the child).
\* Writers w1..w2 take numbers and commit under the store's one write lock,
\* one new number for each item the write changes, so numbers follow the
\* order writes land. The store may also be recreated (a restore or a
\* migration), which starts the numbers again under a new incarnation.
EXTENDS Naturals, FiniteSets
CONSTANTS Items, Writers
VARIABLES stamp, next, lock, held, inc, view, oldest, newest, more, started, again, rinc
vars == <<stamp, next, lock, held, inc, view, oldest, newest, more, started, again, rinc>>

None == "none"
\* A page holds at most this many items; the byte budget may hold fewer.
Page == 2
MaxSeq == 5
\* The first numbers, one per item, as the store holds them when it starts.
First == CHOOSE f \in [Items -> 1..Cardinality(Items)] :
            \A i, j \in Items : i # j => f[i] # f[j]

\* How many numbers one write takes, and which one item `i` gets: one each,
\* in a fixed order of the items.
Width(S) == Cardinality(S)
Num(S, base, i) == base + Cardinality({j \in S : First[j] < First[i]})

Init ==
    /\ stamp = First
    /\ next = Cardinality(Items) + 1
    /\ lock = None
    /\ held = [w \in Writers |-> None]
    /\ inc = 0
    /\ view = [i \in Items |-> 0]
    /\ oldest = 0 /\ newest = 0 /\ more = FALSE
    /\ started = FALSE /\ again = FALSE
    /\ rinc = 0

Quiet == UNCHANGED <<view, oldest, newest, more, started, again, rinc>>

\* A writer opens its transaction: it takes the write lock and a number for
\* each of the one or two items it writes.
Begin(w, S) ==
    /\ held[w] = None /\ next + Width(S) - 1 <= MaxSeq
    /\ lock = None
    /\ lock' = w
    /\ held' = [held EXCEPT ![w] = <<S, next>>]
    /\ next' = next + Width(S)
    /\ UNCHANGED <<stamp, inc>>
    /\ Quiet

\* It commits: each item now carries its number, and readers see them.
Commit(w) ==
    /\ held[w] # None
    /\ stamp' = [i \in Items |-> IF i \in held[w][1] THEN Num(held[w][1], held[w][2], i) ELSE stamp[i]]
    /\ held' = [held EXCEPT ![w] = None]
    /\ lock' = IF lock = w THEN None ELSE lock
    /\ UNCHANGED <<next, inc>>
    /\ Quiet

\* The store is recreated from the same items: numbers start again, and
\* the incarnation every cursor carries changes. It happens once, while
\* the reader holds cursors, and no write follows it in this run, which
\* keeps the run small; the writes before it already took numbers the new
\* store will hand out again.
Recreate ==
    /\ inc = 0 /\ started /\ lock = None /\ \A w \in Writers : held[w] = None
    /\ inc' = 1
    /\ stamp' = First
    /\ next' = MaxSeq + 1
    /\ UNCHANGED <<lock, held>>
    /\ Quiet

Max(S) == CHOOSE s \in S : \A t \in S : t <= s
Min(S) == CHOOSE s \in S : \A t \in S : s <= t

\* Pages are ordered by number, ties broken by a fixed order of the items,
\* as SQL's ORDER BY ... LIMIT does. The `k` newest of `S`, or the oldest.
Key(i) == stamp[i] * 10 + First[i]
Newest(S, k) == {i \in S : Cardinality({j \in S : Key(j) > Key(i)}) < k}
Oldest(S, k) == {i \in S : Cardinality({j \in S : Key(j) < Key(i)}) < k}
Before(c) == {i \in Items : stamp[i] < c}
After(c) == {i \in Items : stamp[i] > c}

\* What a page shows the reader. Seeing an item again at the same number
\* means two pages overlapped.
Show(win) ==
    /\ view' = [i \in Items |-> IF i \in win THEN stamp[i] ELSE view[i]]
    /\ again' = (again \/ \E i \in win : view[i] = stamp[i])

Reading == UNCHANGED <<stamp, next, lock, held, inc>>

\* The first read: the newest page. Its oldest number is the `before`
\* cursor, and the store's newest number the `after` cursor; `more` says
\* older items exist. Every answer carries the incarnation.
Open(k) ==
    /\ ~started /\ rinc = inc
    /\ LET win == Newest(Items, k)
           cut == Min({stamp[i] : i \in win})
       IN /\ Show(win)
          /\ oldest' = cut
          /\ newest' = Max({stamp[i] : i \in Items})
          /\ more' = (Before(cut) # {})
    /\ started' = TRUE
    /\ UNCHANGED rinc
    /\ Reading

\* An older page: the newest items below the cursor. The budget may cut the
\* page short at its old end; the cursor is the oldest item it returned.
Back(k) ==
    /\ started /\ more /\ rinc = inc
    /\ IF Before(oldest) = {}
       THEN /\ more' = FALSE
            /\ UNCHANGED <<view, again, oldest>>
       ELSE LET win == Newest(Before(oldest), k)
                cut == Min({stamp[i] : i \in win})
            IN /\ Show(win)
               /\ oldest' = cut
               /\ more' = (Before(cut) # {})
    /\ UNCHANGED <<newest, started, rinc>>
    /\ Reading

\* What changed since: the oldest items above the `after` cursor. The
\* budget may cut it short at its new end; the cursor is the newest it returned.
Follow(k) ==
    /\ started /\ After(newest) # {} /\ rinc = inc
    /\ LET win == Oldest(After(newest), k)
       IN /\ Show(win)
          /\ newest' = Max({stamp[i] : i \in win})
    /\ UNCHANGED <<oldest, more, started, rinc>>
    /\ Reading

\* A cursor from another incarnation is answered "start over": the reader
\* drops what it holds and opens again.
StartOver ==
    /\ rinc # inc
    /\ rinc' = inc
    /\ view' = [i \in Items |-> 0]
    /\ started' = FALSE /\ oldest' = 0 /\ newest' = 0 /\ more' = FALSE
    /\ UNCHANGED again
    /\ Reading

Next ==
    \/ \E w \in Writers, S \in SUBSET Items :
        S # {} /\ Cardinality(S) <= 2 /\ Begin(w, S)
    \/ \E w \in Writers : Commit(w)
    \/ Recreate
    \/ StartOver
    \/ \E k \in 1..Page : Open(k) \/ Back(k) \/ Follow(k)

Spec == Init /\ [][Next]_vars

\* Between its two cursors the reader holds every item as it now stands,
\* in the incarnation its cursors belong to.
NoneMissed ==
    (started /\ rinc = inc) => \A i \in Items :
        (stamp[i] >= oldest /\ stamp[i] <= newest) => view[i] = stamp[i]

\* Once no older page is left, nothing older than the `before` cursor turns up.
NothingOlderTurnsUp == (started /\ rinc = inc /\ ~more) => Before(oldest) = {}

\* No item shows up twice at the same number.
NoOverlap == ~again
====
