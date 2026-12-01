---- MODULE IssueChildren ----
\* The sub-issue rows of one open issue page. The project's copy is live: it
\* holds every issue the project page or a frame brought. The rows are not a
\* second list: they are the held cards whose parent is this issue. Child
\* pages, bound to the feed, add the children the board never read (old done
\* ones), held but kept off the board. Each open of the page has its own
\* epoch, and a reload that was not resumed swaps the copy and pages again.
EXTENDS Naturals, FiniteSets

CONSTANTS MaxSeq, MaxOpens
Issues == {1, 2, 3}
Max(a, b) == IF a >= b THEN a ELSE b
NoAnswer == [state |-> "none", e |-> 0, i |-> 0, s |-> 0]

VARIABLES seq, stamp, par, cursor, held, heldPar, off, high,
          list, epoch, lc, answer, opens, reloads
vars == <<seq, stamp, par, cursor, held, heldPar, off, high,
          list, epoch, lc, answer, opens, reloads>>

\* Recent: the project page or a frame would bring it. Issue 1 stops being
\* old once it changes.
Fresh(i) == i # 1 \/ stamp[i] > 3
Rows == {i \in Issues: held[i] > 0 /\ heldPar[i]}
OnBoard == {i \in Issues: held[i] > 0 /\ ~off[i]}
Kept(h) == /\ held' = h /\ high' = [i \in Issues |-> Max(high[i], h[i])]

\* Issue 1 is a sub-issue closed long ago: the board never paged it.
\* Issue 2 is an open sub-issue, issue 3 an open issue elsewhere in the
\* project.
Init ==
  /\ seq = 3 /\ stamp = [i \in Issues |-> i]
  /\ par = [i \in Issues |-> i # 3]
  /\ cursor = 3
  /\ held = [i \in Issues |-> IF i = 1 THEN 0 ELSE i]
  /\ heldPar = [i \in Issues |-> i = 2]
  /\ off = [i \in Issues |-> FALSE]
  /\ high = held
  /\ list = "Closed" /\ epoch = 0 /\ lc = 0 /\ answer = NoAnswer
  /\ opens = 0 /\ reloads = 0

\* Any change to an issue, moving it under the parent or out of it included.
\* A changed issue is recent, so the project's feed carries it.
Change(i, p) ==
  /\ seq < MaxSeq
  /\ seq' = seq + 1 /\ stamp' = [stamp EXCEPT ![i] = seq + 1]
  /\ par' = [par EXCEPT ![i] = p]
  /\ UNCHANGED <<cursor, held, heldPar, off, high, list, epoch, lc, answer,
                 opens, reloads>>

\* The next frame: the issue with the lowest change number past the cursor,
\* as it stands, parent included. The feed puts it on the board.
Deliver ==
  /\ \E i \in Issues:
       /\ stamp[i] > cursor
       /\ \A j \in Issues: stamp[j] > cursor => stamp[i] <= stamp[j]
       /\ cursor' = stamp[i]
       /\ Kept([held EXCEPT ![i] = Max(held[i], stamp[i])])
       /\ heldPar' = IF stamp[i] > held[i] THEN [heldPar EXCEPT ![i] = par[i]]
                     ELSE heldPar
       /\ off' = [off EXCEPT ![i] = FALSE]
  /\ UNCHANGED <<seq, stamp, par, list, epoch, lc, answer, opens, reloads>>

\* The person opens the issue: a new epoch, and the rows are read again.
Open ==
  /\ list = "Closed" /\ opens < MaxOpens
  /\ list' = "Reading" /\ epoch' = epoch + 1 /\ lc' = 0 /\ opens' = opens + 1
  /\ UNCHANGED <<seq, stamp, par, cursor, held, heldPar, off, high,
                 answer, reloads>>

Close ==
  /\ list # "Closed"
  /\ list' = "Closed"
  /\ UNCHANGED <<seq, stamp, par, cursor, held, heldPar, off, high,
                 epoch, lc, answer, opens, reloads>>

\* The gateway reads the next child above the list's cursor, by number, as
\* it stands, or says the parent has no more. The answer is in flight.
ReadChild ==
  /\ list = "Reading" /\ answer.state = "none"
  /\ LET above == {i \in Issues: i > lc /\ par[i]} IN
       IF above = {}
       THEN answer' = [state |-> "end", e |-> epoch, i |-> 0, s |-> 0]
       ELSE \E i \in above:
              /\ \A j \in above: i <= j
              /\ answer' = [state |-> "card", e |-> epoch, i |-> i, s |-> stamp[i]]
  /\ UNCHANGED <<seq, stamp, par, cursor, held, heldPar, off, high,
                 list, epoch, lc, opens, reloads>>

\* The answer lands. One from another epoch, or for a list no longer
\* reading, is dropped. A card new to the copy is held off the board.
ApplyChild ==
  /\ answer.state # "none"
  /\ answer' = NoAnswer
  /\ IF answer.e # epoch \/ list # "Reading"
     THEN UNCHANGED <<held, heldPar, off, high, list, lc>>
     ELSE IF answer.state = "end"
     THEN /\ list' = "Complete"
          /\ UNCHANGED <<held, heldPar, off, high, lc>>
     ELSE LET i == answer.i IN
          /\ lc' = i
          /\ Kept([held EXCEPT ![i] = Max(held[i], answer.s)])
          /\ heldPar' = IF answer.s > held[i] THEN [heldPar EXCEPT ![i] = TRUE]
                        ELSE heldPar
          /\ off' = IF held[i] = 0 THEN [off EXCEPT ![i] = TRUE] ELSE off
          /\ UNCHANGED list
  /\ UNCHANGED <<seq, stamp, par, cursor, epoch, opens, reloads>>

\* The feed came back not resumed: the copy is paged again beside and
\* swapped in. Only recent issues come back; every open list reads again.
Reload ==
  /\ reloads < 1 /\ cursor = seq
  /\ reloads' = reloads + 1
  /\ held' = [i \in Issues |-> IF Fresh(i) THEN stamp[i] ELSE 0]
  /\ high' = held'
  /\ heldPar' = [i \in Issues |-> Fresh(i) /\ par[i]]
  /\ off' = [i \in Issues |-> FALSE]
  /\ IF list = "Closed" THEN UNCHANGED <<list, epoch, lc>>
     ELSE /\ list' = "Reading" /\ epoch' = epoch + 1 /\ lc' = 0
  /\ UNCHANGED <<seq, stamp, par, cursor, answer, opens>>

Next ==
  \/ \E i \in Issues, p \in BOOLEAN: Change(i, p)
  \/ Deliver \/ Open \/ Close \/ ReadChild \/ ApplyChild \/ Reload

\* A row never goes back to an older version than one already drawn.
ListNeverBackwards == \A i \in Issues: held[i] = high[i] \/ held[i] = 0
\* A row is the held card itself: one version per issue, whichever list
\* draws it.
SameVersion == \A i \in Rows: held[i] > 0
\* A held card's parent is the store's parent at that version.
MembershipTrue == \A i \in Issues: held[i] = stamp[i] => heldPar[i] = par[i]
\* Complete: every child whose last change the feed has passed is a row.
CompleteIsComplete ==
  list = "Complete" =>
    \A i \in Issues: stamp[i] <= cursor => (i \in Rows <=> par[i])
\* A row read for an earlier open never moves the current list.
ForeignDropped == list = "Reading" => \A i \in Issues: i <= lc => (par[i] => held[i] > 0 \/ stamp[i] > cursor)
\* The board shows only what the project page or the feed would show.
NoBoardLeak == \A i \in OnBoard: Fresh(i)

Spec == Init /\ [][Next]_vars
====
