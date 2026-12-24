---- MODULE ChatView ----
\* A follow of one chat's view. The gateway folds the saved history into a
\* view, a bounded piece at a time, and may have to start over from the
\* beginning. What runs changes the view too and is nowhere in the history.
\* The view is told whole each time, and the client keeps nothing but it.
EXTENDS Naturals
CONSTANTS MaxHead, MaxLive, MaxRestores

\* head: how far the history goes. folded: how far the view got. live: what
\* runs now, as a number. woken: a change since the last read began.
\* read: the view a read took, not told yet. told: the last view told on
\* this connection. shown: what the client shows. whole: it has shown a view
\* of the whole history. back: after that it was shown less than before.
\* name: how often the gateway was restored from a copy, which every view says.
VARIABLES name, head, folded, live, woken, read, told, shown, whole, back
vars == <<name, head, folded, live, woken, read, told, shown, whole, back>>

None == MaxHead + 1
Nothing == [name |-> 0, at |-> None, live |-> None, more |-> TRUE]

Init == /\ name = 0 /\ head = 0 /\ folded = 0 /\ live = 0 /\ woken = TRUE
        /\ read = Nothing /\ told = Nothing /\ shown = Nothing
        /\ whole = FALSE /\ back = FALSE

Save == /\ head < MaxHead /\ head' = head + 1 /\ woken' = TRUE
        /\ UNCHANGED <<name, folded, live, read, told, shown, whole, back>>
Run == /\ live < MaxLive /\ live' = live + 1 /\ woken' = TRUE
       /\ UNCHANGED <<name, head, folded, read, told, shown, whole, back>>
StartOver == /\ folded > 0 /\ folded' = 0 /\ woken' = TRUE
             /\ UNCHANGED <<name, head, live, read, told, shown, whole, back>>

\* The gateway is restored from a copy that ends earlier, and every
\* connection with it.
Restore == /\ name < MaxRestores /\ name' = name + 1
           /\ head' \in 0..head /\ folded' = 0 /\ live' = 0 /\ woken' = TRUE
           /\ read' = Nothing /\ told' = Nothing
           /\ UNCHANGED <<shown, whole, back>>

NoRead == read = Nothing

\* One bounded read. It says whether there is more to read at once.
Read == /\ NoRead /\ woken
        /\ LET at == IF folded < head THEN folded + 1 ELSE folded
           IN /\ folded' = at
              /\ read' = [name |-> name, at |-> at, live |-> live, more |-> at < head]
              /\ woken' = (at < head)
        /\ UNCHANGED <<name, head, live, told, shown, whole, back>>

\* A copy of a chat from another gateway starts over page by page, and says of
\* each page that it is all there is. The next page wakes the next read.
ReadCopy == /\ NoRead /\ woken /\ folded < head
            /\ folded' = folded + 1
            /\ read' = [name |-> name, at |-> folded + 1, live |-> live, more |-> FALSE]
            /\ woken' = (folded + 1 < head)
            /\ UNCHANGED <<name, head, live, told, shown, whole, back>>

\* A client that showed a whole view passes over one that is not whole yet,
\* and one of less history than it shows, whatever that one says of itself. A
\* view of a restored gateway is of another history and is never behind.
Behind == read.name = shown.name /\ read.at < shown.at
HeldBack == whole /\ (read.more \/ Behind)
Tell == /\ ~NoRead /\ read' = Nothing /\ told' = read
        /\ IF read = told \/ HeldBack
             THEN UNCHANGED <<shown, whole, back>>
             ELSE /\ shown' = read /\ whole' = (whole \/ ~read.more)
                  /\ back' = (back \/ (whole /\ Behind))
        /\ UNCHANGED <<name, head, folded, live, woken>>

\* The connection breaks. The next one is told everything again.
Cut == /\ told # Nothing
       /\ read' = Nothing /\ told' = Nothing /\ woken' = TRUE
       /\ UNCHANGED <<name, head, folded, live, shown, whole, back>>

Next == Save \/ Run \/ StartOver \/ Restore \/ Read \/ ReadCopy \/ Tell \/ Cut
Spec == Init /\ [][Next]_vars

TypeOK == /\ name \in 0..MaxRestores
          /\ folded <= head /\ woken \in BOOLEAN /\ whole \in BOOLEAN

NeverBack == ~back

\* With nothing left to do, the client shows the whole history and what runs.
Settles == (NoRead /\ ~woken) =>
             shown = [name |-> name, at |-> head, live |-> live, more |-> FALSE]
====
