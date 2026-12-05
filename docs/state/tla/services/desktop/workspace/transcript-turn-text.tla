---- MODULE TranscriptTurnText ----
EXTENDS Integers, FiniteSets

P == 1..3
N == 3
Bytes == 0..(N - 1)
NoFlight == [on |-> FALSE, place |-> 0, head |-> FALSE, end |-> 0, gen |-> 0, old |-> FALSE, moved |-> FALSE]

VARIABLES listed, vstart, vend, held, old, flight, gen, inc, lost, stuck, doubled
vars == <<listed, vstart, vend, held, old, flight, gen, inc, lost, stuck, doubled>>

First(s) == CHOOSE p \in s : \A q \in s : p <= q
ViewBytes(p, l, v, e) ==
  IF p \notin l THEN {} ELSE IF p = First(l) THEN v..(e - 1) ELSE Bytes
Known(p) == held[p] \cup ViewBytes(p, listed, vstart, vend)
MinOf(s) == CHOOSE b \in s : \A c \in s : b <= c
MaxOf(s) == CHOOSE b \in s : \A c \in s : b >= c
Reaches(bytes, v) == bytes # {} /\ MaxOf(bytes) + 1 >= v
Final(bytes) == bytes # {} /\ (N - 1) \in bytes
Cut(p, bytes, l, v) ==
  IF p \in l /\ p # First(l) THEN {}
  ELSE IF p = First(l) THEN (IF Reaches(bytes, v) THEN {b \in bytes : b < v} ELSE {})
  ELSE IF Final(bytes) THEN bytes ELSE {}
Views == {{3}, {1, 3}}
Frames == {f \in Views \X (0..(N - 1)) \X (1..N) : f[2] < f[3]}
Keepable(p, l, v) ==
  IF p \in l /\ p # First(l) THEN TRUE
  ELSE IF p = First(l) THEN Known(p) = {} \/ Reaches(Known(p), v) \/ v = 0
  ELSE Final(Known(p)) \/ Known(p) = {}
Shrinks(h, l, v, e) ==
  \E p \in P : Keepable(p, l, v) /\ ~(Known(p) \subseteq h[p] \cup ViewBytes(p, l, v, e))

Init ==
  /\ listed = {3} /\ vstart = 1 /\ vend = N
  /\ held = [p \in P |-> {}] /\ old = {}
  /\ flight = NoFlight /\ gen = 0 /\ inc = 0
  /\ lost = FALSE /\ stuck = FALSE /\ doubled = FALSE

ViewMove ==
  /\ \E f \in Frames :
       LET l == f[1] v == f[2] e == f[3] IN
       /\ <<l, v, e>> # <<listed, vstart, vend>>
       /\ Known(First(l)) # {} => e > MaxOf(Known(First(l)))
       /\ listed' = l /\ vstart' = v /\ vend' = e
       /\ held' = [p \in P |-> Cut(p, Known(p), l, v)]
       /\ old' = {p \in old : held'[p] # {}}
       /\ lost' = (lost \/ Shrinks(held', l, v, e))
       /\ flight' = IF flight.on /\ held'[flight.place] \cup ViewBytes(flight.place, l, v, e) # Known(flight.place)
                      THEN [flight EXCEPT !.moved = TRUE] ELSE flight
  /\ UNCHANGED <<gen, inc, stuck, doubled>>

Ask ==
  /\ ~flight.on
  /\ \E p \in P :
       \/ /\ Known(p) = {}
          /\ flight' = [on |-> TRUE, place |-> p, head |-> FALSE, end |-> N, gen |-> gen, old |-> FALSE, moved |-> FALSE]
       \/ /\ Known(p) # {} /\ MinOf(Known(p)) > 0
          /\ flight' = [on |-> TRUE, place |-> p, head |-> TRUE, end |-> MinOf(Known(p)), gen |-> gen, old |-> FALSE, moved |-> FALSE]
  /\ UNCHANGED <<listed, vstart, vend, held, old, gen, inc, lost, stuck, doubled>>

Page == 0..(flight.end - 1)
Fits == ~flight.head \/ (Known(flight.place) # {} /\ flight.end = MinOf(Known(flight.place)))

Land ==
  /\ flight.on
  /\ LET p == flight.place
         joins == flight.gen = gen /\ Fits
         after == IF joins THEN Cut(p, held[p] \cup Page, listed, vstart) ELSE held[p]
     IN /\ held' = [held EXCEPT ![p] = after]
        /\ old' = IF joins /\ flight.old /\ after # {} THEN old \cup {p} ELSE old
        /\ lost' = (lost \/ Shrinks(held', listed, vstart, vend))
        /\ stuck' = (stuck \/ (flight.gen = gen /\ ~flight.moved
                                /\ after \cup ViewBytes(p, listed, vstart, vend) = Known(p)))
        /\ doubled' = (doubled \/ (joins /\ flight.head /\ Page \cap Known(p) # {}))
  /\ flight' = NoFlight
  /\ UNCHANGED <<listed, vstart, vend, gen, inc>>

Forget ==
  /\ gen = 0
  /\ gen' = gen + 1
  /\ held' = [p \in P |-> {}] /\ old' = {}
  /\ UNCHANGED <<listed, vstart, vend, flight, inc, lost, stuck, doubled>>

Reincarnate ==
  /\ inc = 0 /\ gen = 0
  /\ inc' = 1 /\ gen' = gen + 1
  /\ held' = [p \in P |-> {}]
  /\ old' = {p \in P : held'[p] # {}}
  /\ flight' = IF flight.on THEN [flight EXCEPT !.old = TRUE] ELSE flight
  /\ UNCHANGED <<listed, vstart, vend, lost, stuck, doubled>>

Broken == lost \/ stuck \/ doubled \/ old # {}
Next == ~Broken /\ (ViewMove \/ Ask \/ Land \/ Forget \/ Reincarnate)
Spec == Init /\ [][Next]_vars

TypeOK == gen \in 0..1 /\ inc \in 0..1 /\ \A p \in P : held[p] \subseteq Bytes

Contiguous == \A p \in P : Known(p) = {} \/ Known(p) = MinOf(Known(p))..MaxOf(Known(p))

HeldFinal == \A p \in P : p \notin listed => (held[p] = {} \/ Final(held[p]))

NothingUnshown == ~lost

OneHistory == old = {}

ReadFills == ~stuck

OneCopy == ~doubled
====
