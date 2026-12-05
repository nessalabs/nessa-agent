---- MODULE TranscriptTurnText ----
EXTENDS Integers, FiniteSets

P == 1..3
N == 2
Bytes == 0..(N - 1)
NoFlight == [on |-> FALSE, place |-> 0, head |-> FALSE, end |-> 0, gen |-> 0, old |-> FALSE, moved |-> FALSE]

VARIABLES listed, vstart, held, old, flight, gen, inc, lost, stuck, doubled
vars == <<listed, vstart, held, old, flight, gen, inc, lost, stuck, doubled>>

First(s) == CHOOSE p \in s : \A q \in s : p <= q
ViewBytes(p, l, v) ==
  IF p \notin l THEN {} ELSE IF p = First(l) THEN v..(N - 1) ELSE Bytes
Known(p) == held[p] \cup ViewBytes(p, listed, vstart)
MinOf(s) == CHOOSE b \in s : \A c \in s : b <= c
Cut(p, bytes, l, v) ==
  IF p \in l /\ p # First(l) THEN {}
  ELSE IF p = First(l) THEN {b \in bytes : b < v}
  ELSE bytes
Views == {{3}, {1, 3}}
Shrinks(h, l, v) == \E p \in P : ~(Known(p) \subseteq h[p] \cup ViewBytes(p, l, v))

Init ==
  /\ listed = {3} /\ vstart = 1
  /\ held = [p \in P |-> {}] /\ old = {}
  /\ flight = NoFlight /\ gen = 0 /\ inc = 0
  /\ lost = FALSE /\ stuck = FALSE /\ doubled = FALSE

ViewMove ==
  /\ \E l \in Views, v \in Bytes :
       /\ <<l, v>> # <<listed, vstart>>
       /\ listed' = l /\ vstart' = v
       /\ held' = [p \in P |-> Cut(p, Known(p), l, v)]
       /\ old' = {p \in old : held'[p] # {}}
       /\ lost' = (lost \/ Shrinks(held', l, v))
       /\ flight' = IF flight.on /\ held'[flight.place] \cup ViewBytes(flight.place, l, v) # Known(flight.place)
                      THEN [flight EXCEPT !.moved = TRUE] ELSE flight
  /\ UNCHANGED <<gen, inc, stuck, doubled>>

Ask ==
  /\ ~flight.on
  /\ \E p \in P :
       \/ /\ Known(p) = {}
          /\ flight' = [on |-> TRUE, place |-> p, head |-> FALSE, end |-> N, gen |-> gen, old |-> FALSE, moved |-> FALSE]
       \/ /\ Known(p) # {} /\ MinOf(Known(p)) > 0
          /\ flight' = [on |-> TRUE, place |-> p, head |-> TRUE, end |-> MinOf(Known(p)), gen |-> gen, old |-> FALSE, moved |-> FALSE]
  /\ UNCHANGED <<listed, vstart, held, old, gen, inc, lost, stuck, doubled>>

Page == 0..(flight.end - 1)
Fits == ~flight.head \/ (Known(flight.place) # {} /\ flight.end = MinOf(Known(flight.place)))

Land ==
  /\ flight.on
  /\ LET p == flight.place
         joins == flight.gen = gen /\ Fits
         after == IF joins THEN Cut(p, held[p] \cup Page, listed, vstart) ELSE held[p]
     IN /\ held' = [held EXCEPT ![p] = after]
        /\ old' = IF joins /\ flight.old /\ after # {} THEN old \cup {p} ELSE old
        /\ lost' = (lost \/ Shrinks(held', listed, vstart))
        /\ stuck' = (stuck \/ (flight.gen = gen /\ ~flight.moved
                                /\ after \cup ViewBytes(p, listed, vstart) = Known(p)))
        /\ doubled' = (doubled \/ (joins /\ flight.head /\ Page \cap Known(p) # {}))
  /\ flight' = NoFlight
  /\ UNCHANGED <<listed, vstart, gen, inc>>

Forget ==
  /\ gen = 0
  /\ gen' = gen + 1
  /\ held' = [p \in P |-> {}] /\ old' = {}
  /\ UNCHANGED <<listed, vstart, flight, inc, lost, stuck, doubled>>

Reincarnate ==
  /\ inc = 0 /\ gen = 0
  /\ inc' = 1
  /\ \E l \in Views, v \in Bytes :
       /\ listed' = l /\ vstart' = v
       /\ gen' = gen + 1
       /\ held' = [p \in P |-> {}]
       /\ old' = {p \in P : held'[p] # {}}
  /\ flight' = IF flight.on THEN [flight EXCEPT !.old = TRUE] ELSE flight
  /\ UNCHANGED <<lost, stuck, doubled>>

Next == ViewMove \/ Ask \/ Land \/ Forget \/ Reincarnate
Spec == Init /\ [][Next]_vars

TypeOK == gen \in 0..1 /\ inc \in 0..1 /\ \A p \in P : held[p] \subseteq Bytes

Contiguous == \A p \in P : Known(p) = {} \/ Known(p) = MinOf(Known(p))..(N - 1)

NothingUnshown == ~lost

OneHistory == old = {}

ReadFills == ~stuck

OneCopy == ~doubled
====
