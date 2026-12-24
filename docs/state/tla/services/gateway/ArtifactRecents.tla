---- MODULE ArtifactRecents ----
\* The Library's Recents order for one reader: artifacts.list with sort
\* recent walks the listing rows by key = max(row's recent_ms, the reader's
\* opened mark), newest first, with seq breaking ties, one row a page here.
\* The cursor is (key, seq). A row's recent_ms is its first recorded_at and
\* only moves forward: a new head takes max(recent_ms, its recorded_at).
\* The reader's opened mark is written from the gateway clock and only when
\* it moves forward by at least the threshold. A new head of a row takes
\* the next seq. Each write reads the gateway wall clock, which can step
\* back, so each write's time is any time at all.
\* Admission, the owed drain, removal and the file's incarnation are
\* ArtifactIndex's; here every row is listed, admitted and drained at once.
EXTENDS Naturals, FiniteSets

CONSTANTS Arts, MaxT, Thr, MaxWrites

VARIABLES recent, mark, rs, seq, writes, wst, cur, seen, stable, dup
vars == <<recent, mark, rs, seq, writes, wst, cur, seen, stable, dup>>

\* Times are 1..MaxT.
\* recent[a]: the row's recent_ms; 0 is no row yet.
\* mark[a]: the reader's opened mark of a; 0 none.
\* rs[a]: the row's seq. seq: the listing's sequence.
\* writes: publishes and opens so far, bounded.
\* The walk: wst ("idle", "walk", "done"); cur its cursor <<key, seq>>
\*   (<<0, 0>> before the first page); seen the rows given; stable the rows
\*   whose key and seq have not moved since the walk began; dup a row was
\*   given twice (ghost).

Init ==
  /\ recent = [a \in Arts |-> 0] /\ mark = [a \in Arts |-> 0]
  /\ rs = [a \in Arts |-> 0] /\ seq = 0 /\ writes = 0
  /\ wst = "idle" /\ cur = <<0, 0>> /\ seen = {} /\ stable = {} /\ dup = FALSE

Max(x, y) == IF x >= y THEN x ELSE y
Listed(a) == recent[a] # 0

\* The row's place in the Recents order.
Key(a) == <<Max(recent[a], mark[a]), rs[a]>>
\* Newest first: k comes after the cursor c when it is smaller, by key and
\* then by seq.
Below(k, c) == k[1] < c[1] \/ (k[1] = c[1] /\ k[2] < c[2])
After(k) == cur = <<0, 0>> \/ Below(k, cur)
\* The page gives the row with the greatest place.
First(r, rows) == \A s \in rows : ~Below(Key(r), Key(s))

\* A new head recorded at t keeps the row's recent_ms when that is later.
Floor(a, t) == Max(recent[a], t)
\* A mark is written at t only when it moves forward by the threshold.
Forward(a, t) == mark[a] = 0 \/ t >= mark[a] + Thr

\* A first or new head, recorded at t, is drained into the row with the
\* next seq.
Publish(a, t) ==
  /\ writes < MaxWrites
  /\ writes' = writes + 1
  /\ recent' = [recent EXCEPT ![a] = Floor(a, t)]
  /\ rs' = [rs EXCEPT ![a] = seq + 1] /\ seq' = seq + 1
  /\ stable' = stable \ {a}
  /\ UNCHANGED <<mark, wst, cur, seen, dup>>

\* artifacts.markOpened on a listed row at t.
Open(a, t) ==
  /\ writes < MaxWrites /\ Listed(a)
  /\ writes' = writes + 1
  /\ IF Forward(a, t)
     THEN /\ mark' = [mark EXCEPT ![a] = t]
          /\ stable' = IF Max(recent[a], t) = Max(recent[a], mark[a])
                       THEN stable ELSE stable \ {a}
     ELSE UNCHANGED <<mark, stable>>
  /\ UNCHANGED <<recent, rs, seq, wst, cur, seen, dup>>

StartWalk ==
  /\ wst = "idle"
  /\ wst' = "walk" /\ cur' = <<0, 0>> /\ seen' = {}
  /\ stable' = {a \in Arts : Listed(a)}
  /\ UNCHANGED <<recent, mark, rs, seq, writes, dup>>

Page ==
  /\ wst = "walk"
  /\ LET rows == {a \in Arts : Listed(a) /\ After(Key(a))}
     IN IF rows = {}
        THEN /\ wst' = "done"
             /\ UNCHANGED <<cur, seen, dup>>
        ELSE \E r \in rows :
               /\ First(r, rows)
               /\ dup' = (dup \/ r \in seen)
               /\ seen' = seen \cup {r}
               /\ cur' = Key(r)
               /\ UNCHANGED wst
  /\ UNCHANGED <<recent, mark, rs, seq, writes, stable>>

Next ==
  \/ StartWalk \/ Page
  \/ \E a \in Arts, t \in 1..MaxT : Publish(a, t) \/ Open(a, t)

Spec == Init /\ [][Next]_vars

\* A walk never gives one row twice: a row's place only moves toward the
\* front, so a row given stays above the cursor.
WalkNoRepeat == ~dup

\* A finished walk gave every row whose place did not move during it.
WalkMissesNone == wst = "done" => stable \subseteq seen

\* Every time stays in its bounds.
TypeOK == \A a \in Arts : mark[a] <= MaxT /\ recent[a] <= MaxT
====
