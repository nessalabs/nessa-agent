---- MODULE ChatView ----
\* A follow of one chat's view. The gateway folds the saved history into a
\* view, a bounded piece at a time, and may have to start over from the
\* beginning. What runs changes the view too and is nowhere in the history.
\* The view is told whole each time, and the client keeps nothing but it.
EXTENDS Naturals
CONSTANTS MaxHead, MaxLive

\* head: how far the history goes. folded: how far the view got. live: what
\* runs now, as a number. woken: a change since the last read began.
\* read: the view a read took, not told yet. told: the last view told on
\* this connection. shown: what the client shows. whole: it has shown a view
\* of the whole history. back: after that it was shown less than before.
VARIABLES head, folded, live, woken, read, told, shown, whole, back
vars == <<head, folded, live, woken, read, told, shown, whole, back>>

None == MaxHead + 1
Nothing == [at |-> None, live |-> None, more |-> TRUE]

Init == /\ head = 0 /\ folded = 0 /\ live = 0 /\ woken = TRUE
        /\ read = Nothing /\ told = Nothing /\ shown = Nothing
        /\ whole = FALSE /\ back = FALSE

Save == /\ head < MaxHead /\ head' = head + 1 /\ woken' = TRUE
        /\ UNCHANGED <<folded, live, read, told, shown, whole, back>>
Run == /\ live < MaxLive /\ live' = live + 1 /\ woken' = TRUE
       /\ UNCHANGED <<head, folded, read, told, shown, whole, back>>
StartOver == /\ folded > 0 /\ folded' = 0 /\ woken' = TRUE
             /\ UNCHANGED <<head, live, read, told, shown, whole, back>>

NoRead == read = Nothing

\* One bounded read. It says whether there is more to read at once.
Read == /\ NoRead /\ woken
        /\ LET at == IF folded < head THEN folded + 1 ELSE folded
           IN /\ folded' = at
              /\ read' = [at |-> at, live |-> live, more |-> at < head]
              /\ woken' = (at < head)
        /\ UNCHANGED <<head, live, told, shown, whole, back>>

\* A copy of a chat from another gateway starts over page by page, and says of
\* each page that it is all there is. The next page wakes the next read.
ReadCopy == /\ NoRead /\ woken /\ folded < head
            /\ folded' = folded + 1
            /\ read' = [at |-> folded + 1, live |-> live, more |-> FALSE]
            /\ woken' = (folded + 1 < head)
            /\ UNCHANGED <<head, live, told, shown, whole, back>>

\* A client that showed a whole view passes over one that is not whole yet,
\* and one of less history than it shows, whatever that one says of itself.
HeldBack == whole /\ (read.more \/ read.at < shown.at)
Tell == /\ ~NoRead /\ read' = Nothing /\ told' = read
        /\ IF read = told \/ HeldBack
             THEN UNCHANGED <<shown, whole, back>>
             ELSE /\ shown' = read /\ whole' = (whole \/ ~read.more)
                  /\ back' = (back \/ (whole /\ read.at < shown.at))
        /\ UNCHANGED <<head, folded, live, woken>>

\* The connection breaks. The next one is told everything again.
Cut == /\ told # Nothing
       /\ read' = Nothing /\ told' = Nothing /\ woken' = TRUE
       /\ UNCHANGED <<head, folded, live, shown, whole, back>>

Next == Save \/ Run \/ StartOver \/ Read \/ ReadCopy \/ Tell \/ Cut
Spec == Init /\ [][Next]_vars

TypeOK == /\ folded <= head /\ woken \in BOOLEAN /\ whole \in BOOLEAN

NeverBack == ~back

\* With nothing left to do, the client shows the whole history and what runs.
Settles == (NoRead /\ ~woken) =>
             shown = [at |-> head, live |-> live, more |-> FALSE]
====
