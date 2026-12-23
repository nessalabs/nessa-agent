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
\* - The Type menu offers kinds from an older question, or from part of the
\*   computers, as if they were the current question's (MenuFresh). Each
\*   computer's first page names the kinds that exist for the question (or
\*   says it does not know); the menu offers their union once every computer
\*   has answered, and until then keeps what it offered last.
\*
\* - A refresh of the same question takes rows away under the person, because
\*   its first pages hold fewer rows than were drawn, or because a computer
\*   did not answer (NeverShrinks). The rows drawn before are held until the
\*   new list is as long or has ended, and a computer that failed keeps its
\*   held rows.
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

\* What each computer's first page says exists for each question: a set of
\* kinds, or Unknown (a gateway past its kinds limit of chats, or with a chat
\* the policy could not decide). Every
\* value here is a set, so TLC compares like with like: Unknown, Pending and
\* All are sets holding one marker no kind is named.
Unknown == {"?unknown"}
Pending == {"?pending"}
All == {"?all"}
Kinds ==
  [a \in Asks |->
    [g \in Gateways |->
      IF a = 1 THEN (IF g = 1 THEN {"document"} ELSE {"image", "document"})
               ELSE (IF g = 1 THEN {"code"} ELSE Unknown)]]

\* What the menu should offer for a question every computer has answered.
MenuFor(a) ==
  IF \E g \in Gateways : Kinds[a][g] = Unknown THEN All
  ELSE UNION {Kinds[a][g] : g \in Gateways}

\* The same, from what the feed heard; Pending while a first page is out.
Heard(k) ==
  IF \E g \in Gateways : k[g] = Pending THEN Pending
  ELSE IF \E g \in Gateways : k[g] = Unknown THEN All
  ELSE UNION {k[g] : g \in Gateways}

VARIABLES ask, asks, loaded, buf, more, loading, inflight, shown, heard, menu,
  holding, held, failed, longest
vars == <<ask, asks, loaded, buf, more, loading, inflight, shown, heard, menu,
          holding, held, failed, longest>>

\* What the list draws: the held rows while a refresh is catching up.
Drawn == IF holding THEN held ELSE shown
Most(x, y) == IF x >= y THEN x ELSE y

Init ==
  /\ ask = 1 /\ asks = 1
  /\ loaded = [g \in Gateways |-> 0]
  /\ buf = [g \in Gateways |-> <<>>]
  /\ more = [g \in Gateways |-> TRUE]
  /\ loading = [g \in Gateways |-> FALSE]
  /\ inflight = {}
  /\ shown = <<>>
  /\ heard = [g \in Gateways |-> Pending]
  /\ menu = {}
  /\ holding = FALSE /\ held = <<>>
  /\ failed = [g \in Gateways |-> FALSE]
  /\ longest = 0

\* The person changes a filter or the view refreshes: a new question. What
\* was drawn and what was waiting belong to the old one.
Again(a, keep) ==
  /\ asks < MaxAsks
  /\ asks' = asks + 1
  /\ ask' = a
  /\ loaded' = [g \in Gateways |-> 0]
  /\ buf' = [g \in Gateways |-> <<>>]
  /\ more' = [g \in Gateways |-> TRUE]
  /\ loading' = [g \in Gateways |-> FALSE]
  /\ shown' = <<>>
  /\ heard' = [g \in Gateways |-> Pending]
  /\ failed' = [g \in Gateways |-> FALSE]
  /\ holding' = keep
  /\ held' = IF keep THEN Drawn ELSE <<>>
  /\ longest' = IF keep THEN longest ELSE 0
  /\ UNCHANGED <<inflight, menu>>

Ask(a) == Again(a, FALSE)
\* With nothing drawn a refresh is Ask(ask).
Refresh == Drawn # <<>> /\ Again(ask, TRUE)

\* A computer with more and nothing waiting is asked for its next page.
Fetch(g) ==
  /\ more[g] /\ ~loading[g] /\ buf[g] = <<>>
  /\ loading' = [loading EXCEPT ![g] = TRUE]
  /\ inflight' = inflight \cup {[g |-> g, asks |-> asks, from |-> loaded[g], a |-> ask]}
  /\ UNCHANGED <<ask, asks, loaded, buf, more, shown, heard, menu, holding, held, failed, longest>>

\* An answer arrives. One sent for an older question is dropped.
Answer(m) ==
  /\ inflight' = inflight \ {m}
  /\ IF m.asks = asks
       THEN LET row == Lists[m.a][m.g][m.from + 1] IN
            /\ buf' = [buf EXCEPT ![m.g] = Append(@, [id |-> row.id, t |-> row.t, p |-> row.p, asks |-> m.asks])]
            /\ loaded' = [loaded EXCEPT ![m.g] = m.from + 1]
            /\ more' = [more EXCEPT ![m.g] = m.from + 1 < Len(Lists[m.a][m.g])]
            /\ loading' = [loading EXCEPT ![m.g] = FALSE]
            /\ heard' = IF m.from = 0 THEN [heard EXCEPT ![m.g] = Kinds[m.a][m.g]] ELSE heard
            /\ menu' = IF Heard(heard') = Pending THEN menu ELSE Heard(heard')
       ELSE UNCHANGED <<buf, loaded, more, loading, heard, menu>>
  /\ UNCHANGED <<ask, asks, shown, holding, held, failed, longest>>

\* A computer does not answer. The rows last read from it stand in for what it
\* would have said. Checked during a refresh: at any other time no rows are
\* held, so the failure only leaves that computer out.
IsRowOf(g, id) == \E i \in 1..Len(Lists[ask][g]) : Lists[ask][g][i].id = id
Seen(id) ==
  \/ \E i \in 1..Len(shown) : shown[i].id = id
  \/ \E g \in Gateways : \E i \in 1..Len(buf[g]) : buf[g][i].id = id
Kept(g) ==
  IF ~holding THEN <<>>
  ELSE LET Wanted(row) == IsRowOf(g, row.id) /\ ~Seen(row.id)
           rows == SelectSeq(held, Wanted)
       IN [i \in 1..Len(rows) |-> [rows[i] EXCEPT !.asks = asks]]

Fail(m) ==
  /\ holding /\ m.asks = asks
  /\ inflight' = inflight \ {m}
  /\ buf' = [buf EXCEPT ![m.g] = @ \o Kept(m.g)]
  /\ more' = [more EXCEPT ![m.g] = FALSE]
  /\ loading' = [loading EXCEPT ![m.g] = FALSE]
  /\ failed' = [failed EXCEPT ![m.g] = TRUE]
  /\ heard' = IF m.from = 0 THEN [heard EXCEPT ![m.g] = {}] ELSE heard
  /\ menu' = IF Heard(heard') = Pending THEN menu ELSE Heard(heard')
  /\ UNCHANGED <<ask, asks, loaded, shown, holding, held, longest>>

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
  /\ longest' = Most(longest, Len(IF holding THEN held ELSE shown'))
  /\ UNCHANGED <<ask, asks, loaded, more, loading, inflight, heard, menu, holding, held, failed>>

\* The new list has caught up with the held rows, or has ended.
Release ==
  /\ holding
  /\ \A g \in Gateways : loaded[g] > 0 \/ failed[g]
  /\ \/ Len(shown) >= Len(held)
     \/ \A g \in Gateways : ~more[g] /\ ~loading[g] /\ buf[g] = <<>>
  /\ holding' = FALSE /\ held' = <<>>
  /\ longest' = Most(longest, Len(shown))
  /\ UNCHANGED <<ask, asks, loaded, buf, more, loading, inflight, shown, heard, menu, failed>>

Next ==
  \/ \E a \in Asks : Ask(a)
  \/ \E g \in Gateways : Fetch(g)
  \/ Refresh
  \/ \E m \in inflight : Answer(m) \/ Fail(m)
  \/ Release
  \/ Emit

Spec == Init /\ [][Next]_vars

Ids(s) == [i \in 1..Len(s) |-> s[i].id]
AllAnswer == \A g \in Gateways : ~failed[g]
Done == \A g \in Gateways : ~more[g] /\ ~loading[g] /\ buf[g] = <<>>

TypeOK ==
  /\ ask \in Asks /\ asks \in 1..MaxAsks
  /\ \A g \in Gateways : loaded[g] \in 0..2 /\ more[g] \in BOOLEAN /\ loading[g] \in BOOLEAN

\* Every drawn row answers the question asked now.
Fresh == \A i \in 1..Len(shown) : shown[i].asks = asks

\* What is drawn is the start of the whole merged list: no later page ever
\* has to put a row above one already drawn.
Prefix == AllAnswer => Ids(shown) = Ids(SubSeq(Merged(ask), 1, Len(shown)))

\* Once every computer has said it has no more, everything is drawn.
WholeWhenDone == Done /\ AllAnswer => Ids(shown) = Ids(Merged(ask))

\* Once every computer has answered the question's first page, the menu offers
\* exactly that question's kinds; before then, only what some question offered,
\* or nothing before the first answers.
MenuFresh ==
  /\ (AllAnswer /\ \A g \in Gateways : loaded[g] >= 1) => menu = MenuFor(ask)
  /\ menu = All \/ \E a \in Asks : menu \subseteq UNION {Kinds[a][g] : g \in Gateways}

\* A row is drawn once.
NoTwice == \A i, j \in 1..Len(shown) : i # j => shown[i].id # shown[j].id

\* Until the question changes the list never draws fewer rows than it did.
NeverShrinks == Len(Drawn) >= longest
====
