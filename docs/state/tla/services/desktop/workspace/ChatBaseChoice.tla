------------------------ MODULE ChatBaseChoice ------------------------
EXTENDS Naturals

VARIABLES pick, lock, net, waits, asks, chat, known, lost

vars == <<pick, lock, net, waits, asks, chat, known, lost>>

Places == {"folder", "own"}
Requests == [id: 1..3, place: Places]

TypeOK ==
    /\ pick \in Places
    /\ lock \in {"open", "asked", "unsure"}
    /\ net \subseteq Requests
    /\ waits \subseteq 1..3
    /\ asks \in 0..3
    /\ chat \in Places \cup {"none"}
    /\ known \in BOOLEAN
    /\ lost \in BOOLEAN

Init ==
    /\ pick = "folder" /\ lock = "open" /\ net = {} /\ waits = {} /\ asks = 0
    /\ chat = "none" /\ known = FALSE /\ lost = FALSE

Pick(place) ==
    /\ ~known /\ lock = "open" /\ waits = {}
    /\ pick' = place
    /\ UNCHANGED <<lock, net, waits, asks, chat, known, lost>>

Ask ==
    /\ ~known /\ asks < 3
    /\ asks' = asks + 1
    /\ pick' \in IF lock = "open" THEN Places ELSE {pick}
    /\ net' = net \cup {[id |-> asks + 1, place |-> pick']}
    /\ waits' = waits \cup {asks + 1}
    /\ lock' = IF lock = "unsure" THEN "unsure" ELSE "asked"
    /\ UNCHANGED <<chat, known, lost>>

Made(request) ==
    /\ request \in net
    /\ net' = net \ {request}
    /\ chat' = IF chat = "none" THEN request.place ELSE chat
    /\ \/ known' = (known \/ request.id \in waits) /\ waits' = waits \ {request.id}
       \/ UNCHANGED <<known, waits>>
    /\ UNCHANGED <<pick, lock, asks, lost>>

Refused(request) ==
    /\ request \in net /\ chat = "none"
    /\ net' = net \ {request}
    /\ \/ /\ request.id \in waits
          /\ waits' = waits \ {request.id}
          /\ lock' = IF lock = "asked" /\ waits' = {} THEN "open" ELSE lock
       \/ UNCHANGED <<waits, lock>>
    /\ UNCHANGED <<pick, asks, chat, known, lost>>

GiveUp(id) ==
    /\ id \in waits
    /\ waits' = waits \ {id}
    /\ lock' = "unsure" /\ lost' = TRUE
    /\ UNCHANGED <<pick, net, asks, chat, known>>

Restart ==
    /\ waits # {}
    /\ waits' = {} /\ lock' = "unsure" /\ lost' = TRUE
    /\ UNCHANGED <<pick, net, asks, chat, known>>

Learn ==
    /\ chat # "none" /\ ~known
    /\ known' = TRUE
    /\ UNCHANGED <<pick, lock, net, waits, asks, chat, lost>>

Next ==
    \/ \E place \in Places: Pick(place)
    \/ Ask
    \/ \E request \in net: Made(request) \/ Refused(request)
    \/ \E id \in waits: GiveUp(id)
    \/ Restart
    \/ Learn

Spec == Init /\ [][Next]_vars

ChatIsWhereShown == chat # "none" => chat = pick
OnePlaceAsked == \A request \in net: request.place = pick
LockHasReason ==
    /\ lock = "asked" => waits # {} \/ chat # "none"
    /\ lock = "unsure" => lost
=============================================================================
