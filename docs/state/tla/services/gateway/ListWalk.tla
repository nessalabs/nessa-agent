---- MODULE ListWalk ----
\* A follow of the chat list reads several catalogues, a person's own and
\* each team's, one after the other, while a chat moves between them. Each
\* catalogue counts its own changes, so a place holds one mark for each. A
\* read walks what changed after each mark up to the head it met there,
\* then looks up whether a chat that left one catalogue is listed now. The
\* changes go out one at a time, each with its own place, and the
\* connection can break between any two.
EXTENDS Naturals, Sequences
CONSTANTS Catalogues, MaxHead

Order == <<"own", "team">>

Nowhere == "nowhere"

\* at: the catalogue that lists the chat, or Nowhere.
\* head: each catalogue's newest revision. touched: the revision of the
\* chat's entry in each catalogue (0: it was never there).
\* mark: the place the client goes on from. next: which catalogue the read
\* walks next (0: no read runs). met: the heads met so far. found: what the
\* read says, in order: listed or gone, and the marks after it.
\* held: whether the client shows the chat.
VARIABLES at, head, touched, mark, next, met, found, telling, held
vars == <<at, head, touched, mark, next, met, found, telling, held>>
Store == <<at, head, touched>>

Zero == [c \in Catalogues |-> 0]
Init == /\ at = Nowhere /\ head = Zero /\ touched = Zero /\ mark = Zero
        /\ next = 0 /\ met = Zero /\ found = <<>> /\ telling = FALSE
        /\ held = FALSE

\* The chat is created, changed, moved or taken off the list. The
\* catalogue it leaves and the one it comes to each count a change.
Write(to) ==
  LET moved == {at, to} \cap Catalogues
      counted == [c \in Catalogues |-> IF c \in moved THEN head[c] + 1 ELSE head[c]]
  IN /\ moved # {}
     /\ \A c \in moved: head[c] < MaxHead
     /\ at' = to /\ head' = counted
     /\ touched' = [c \in Catalogues |-> IF c \in moved THEN counted[c] ELSE touched[c]]
     /\ UNCHANGED <<mark, next, met, found, telling, held>>

Quiet == next = 0 /\ ~telling
Behind == \E c \in Catalogues: mark[c] < head[c]
Begin == /\ Quiet /\ Behind
         /\ next' = 1 /\ met' = mark /\ found' = <<>>
         /\ UNCHANGED <<at, head, touched, mark, telling, held>>

Walk == /\ next \in 1..Len(Order)
        /\ LET c == Order[next]
               marks == [met EXCEPT ![c] = head[c]]
           IN /\ met' = marks
              /\ found' = IF touched[c] > mark[c]
                            THEN Append(found, [lists |-> at = c, marks |-> marks])
                            ELSE found
        /\ next' = next + 1
        /\ UNCHANGED <<at, head, touched, mark, telling, held>>

ListedNow == at # Nowhere
Check == /\ next = Len(Order) + 1
         /\ found' = [i \in 1..Len(found) |->
                       IF found[i].lists THEN found[i]
                       ELSE [found[i] EXCEPT !.lists = ListedNow]]
         /\ next' = 0 /\ telling' = TRUE
         /\ UNCHANGED <<at, head, touched, mark, met, held>>

Tell == /\ telling /\ found # <<>>
        /\ held' = Head(found).lists /\ mark' = Head(found).marks
        /\ found' = Tail(found)
        /\ UNCHANGED <<at, head, touched, next, met, telling>>

Rest == /\ telling /\ found = <<>>
        /\ mark' = met /\ telling' = FALSE
        /\ UNCHANGED <<at, head, touched, next, met, found, held>>

\* The connection breaks: what was not told is lost, the place stays.
Cut == /\ ~Quiet
       /\ next' = 0 /\ telling' = FALSE /\ found' = <<>>
       /\ UNCHANGED <<at, head, touched, mark, met, held>>

Next == \/ \E to \in Catalogues \cup {Nowhere}: Write(to)
        \/ Begin \/ Walk \/ Check \/ Tell \/ Rest \/ Cut
Spec == Init /\ [][Next]_vars

TypeOK == /\ next \in 0..(Len(Order) + 1) /\ held \in BOOLEAN
          /\ \A c \in Catalogues: mark[c] <= head[c]

\* With nothing left to read, the client shows the chat exactly when a
\* catalogue it follows lists it.
Converges == (Quiet /\ ~Behind) => (held = (at # Nowhere))
====
