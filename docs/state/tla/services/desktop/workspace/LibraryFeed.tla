---- MODULE LibraryFeed ----
\* The desktop Library (and a project's Artifacts tab) reads artifact.library
\* from every computer the window shows, one page at a time, and draws one
\* list. Each computer pages its own rows in the order the question's sort
\* names; the window merges them by the same key: when each was recorded
\* for Artifacts (sort newest), and the place the gateway gives each row for
\* Recents (sort recent: the latest of its publish and the person's open).
\* A merge by any other key than the one the computers paged by draws a row
\* that a later page must slot above.
\*
\* The feed reducer (`library/model/library-feed.ts`) is the one owner of
\* what the list draws. Two things can go wrong:
\*
\* - An answer to an older question (filters changed, or the view refreshed)
\*   arrives after the newer question was sent. It must be dropped, or rows
\*   another filter chose show under this one (Fresh).
\* - A row is drawn before a computer that still has pages has said what it
\*   holds above that row. A later page would then have to slot a row above
\*   ones already drawn, and the list would jump (Prefix). A computer's rows
\*   are drawn only while every computer with more pages has a row waiting.
\*
\* Each computer's rows are a fixed list per question; pages hold one row.
\* Answers arrive in any order, and the person may ask again at any moment.
EXTENDS Naturals, Sequences

CONSTANT MaxAsks

Gateways == {1, 2}
Asks == {1, 2}

\* Question 1 is the Artifacts tab (sort newest), question 2 Recents (sort
\* recent). A row has its recorded time t and its Recents place p (never
\* below t). What each computer lists for each question, in its own paging
\* order. The keys interleave, so the merge needs rows from both; under
\* Recents the order by t differs from the order by p.
Sort == [a \in Asks |-> IF a = 1 THEN "newest" ELSE "recent"]

Lists ==
  [a \in Asks |->
    [g \in Gateways |->
      IF a = 1
        THEN (IF g = 1 THEN <<[id |-> "a", t |-> 4, p |-> 4], [id |-> "b", t |-> 2, p |-> 6]>>
                       ELSE <<[id |-> "c", t |-> 3, p |-> 3], [id |-> "d", t |-> 1, p |-> 1]>>)
        ELSE (IF g = 1 THEN <<[id |-> "e", t |-> 1, p |-> 6], [id |-> "h", t |-> 3, p |-> 3]>>
                       ELSE <<[id |-> "f", t |-> 5, p |-> 5], [id |-> "g", t |-> 2, p |-> 2]>>)]]

\* The key the window merges by: the one the question's sort pages by.
Key(a, row) == IF Sort[a] = "recent" THEN row.p ELSE row.t

RECURSIVE MergeOf(_, _, _)
MergeOf(a, x, y) ==
  IF x = <<>> THEN y
  ELSE IF y = <<>> THEN x
  ELSE IF Key(a, Head(x)) >= Key(a, Head(y)) THEN <<Head(x)>> \o MergeOf(a, Tail(x), y)
  ELSE <<Head(y)>> \o MergeOf(a, x, Tail(y))

Merged(a) == MergeOf(a, Lists[a][1], Lists[a][2])

VARIABLES ask, asks, loaded, buf, more, loading, inflight, shown
vars == <<ask, asks, loaded, buf, more, loading, inflight, shown>>

Init ==
  /\ ask = 1 /\ asks = 1
  /\ loaded = [g \in Gateways |-> 0]
  /\ buf = [g \in Gateways |-> <<>>]
  /\ more = [g \in Gateways |-> TRUE]
  /\ loading = [g \in Gateways |-> FALSE]
  /\ inflight = {}
  /\ shown = <<>>

\* The person changes a filter or the view refreshes: a new question. What
\* was drawn and what was waiting belong to the old one.
Ask(a) ==
  /\ asks < MaxAsks
  /\ asks' = asks + 1
  /\ ask' = a
  /\ loaded' = [g \in Gateways |-> 0]
  /\ buf' = [g \in Gateways |-> <<>>]
  /\ more' = [g \in Gateways |-> TRUE]
  /\ loading' = [g \in Gateways |-> FALSE]
  /\ shown' = <<>>
  /\ UNCHANGED inflight

\* A computer with more and nothing waiting is asked for its next page.
Fetch(g) ==
  /\ more[g] /\ ~loading[g] /\ buf[g] = <<>>
  /\ loading' = [loading EXCEPT ![g] = TRUE]
  /\ inflight' = inflight \cup {[g |-> g, asks |-> asks, from |-> loaded[g], a |-> ask]}
  /\ UNCHANGED <<ask, asks, loaded, buf, more, shown>>

\* An answer arrives. One sent for an older question is dropped.
Answer(m) ==
  /\ inflight' = inflight \ {m}
  /\ IF m.asks = asks
       THEN LET row == Lists[m.a][m.g][m.from + 1] IN
            /\ buf' = [buf EXCEPT ![m.g] = Append(@, [id |-> row.id, t |-> row.t, p |-> row.p, asks |-> m.asks])]
            /\ loaded' = [loaded EXCEPT ![m.g] = m.from + 1]
            /\ more' = [more EXCEPT ![m.g] = m.from + 1 < Len(Lists[m.a][m.g])]
            /\ loading' = [loading EXCEPT ![m.g] = FALSE]
       ELSE UNCHANGED <<buf, loaded, more, loading>>
  /\ UNCHANGED <<ask, asks, shown>>

\* Draw the first waiting row by the question's key, only while every
\* computer that may still hold rows above it has one waiting.
Ready(g) == buf[g] # <<>> \/ (~more[g] /\ ~loading[g])
Newest(g) ==
  /\ buf[g] # <<>>
  /\ \A h \in Gateways : buf[h] # <<>> =>
       (Key(ask, Head(buf[g])) > Key(ask, Head(buf[h]))
        \/ (Key(ask, Head(buf[g])) = Key(ask, Head(buf[h])) /\ g <= h))

Emit ==
  /\ \A h \in Gateways : Ready(h)
  /\ \E g \in Gateways :
       /\ Newest(g)
       /\ shown' = Append(shown, Head(buf[g]))
       /\ buf' = [buf EXCEPT ![g] = Tail(@)]
  /\ UNCHANGED <<ask, asks, loaded, more, loading, inflight>>

Next ==
  \/ \E a \in Asks : Ask(a)
  \/ \E g \in Gateways : Fetch(g)
  \/ \E m \in inflight : Answer(m)
  \/ Emit

Spec == Init /\ [][Next]_vars

Ids(s) == [i \in 1..Len(s) |-> s[i].id]
Done == \A g \in Gateways : ~more[g] /\ ~loading[g] /\ buf[g] = <<>>

TypeOK ==
  /\ ask \in Asks /\ asks \in 1..MaxAsks
  /\ \A g \in Gateways : loaded[g] \in 0..2 /\ more[g] \in BOOLEAN /\ loading[g] \in BOOLEAN

\* Every drawn row answers the question asked now.
Fresh == \A i \in 1..Len(shown) : shown[i].asks = asks

\* What is drawn is the start of the whole merged list: no later page ever
\* has to put a row above one already drawn.
Prefix == Ids(shown) = Ids(SubSeq(Merged(ask), 1, Len(shown)))

\* Once every computer has said it has no more, everything is drawn.
WholeWhenDone == Done => Ids(shown) = Ids(Merged(ask))

\* A row is drawn once.
NoTwice == \A i, j \in 1..Len(shown) : i # j => shown[i].id # shown[j].id
====
