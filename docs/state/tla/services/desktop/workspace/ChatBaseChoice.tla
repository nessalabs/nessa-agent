------------------------ MODULE ChatBaseChoice ------------------------
EXTENDS Naturals

VARIABLES usual, start, picked, pick, lock, net, waits, asks, chat, known, lost

vars == <<usual, start, picked, pick, lock, net, waits, asks, chat, known, lost>>

Places == {"folder", "own"}
Requests == [id: 1..3, place: Places, missesUsual: BOOLEAN]

Usual ==
    CASE usual = "own" /\ start = "unread" -> "unread"
      [] usual = "own" /\ start = "branch" -> "own"
      [] OTHER -> "folder"

Shown == IF picked THEN pick ELSE Usual

TypeOK ==
    /\ usual \in {"folder", "own"}
    /\ start \in {"unread", "none", "branch"}
    /\ picked \in BOOLEAN
    /\ pick \in Places
    /\ lock \in {"open", "asked", "unsure"}
    /\ net \subseteq Requests
    /\ waits \subseteq 1..3
    /\ asks \in 0..3
    /\ chat \in Places \cup {"none"}
    /\ known \in BOOLEAN
    /\ lost \in BOOLEAN

Init ==
    /\ usual \in {"folder", "own"} /\ start = "unread"
    /\ picked = FALSE /\ pick = "folder" /\ lock = "open"
    /\ net = {} /\ waits = {} /\ asks = 0
    /\ chat = "none" /\ known = FALSE /\ lost = FALSE

ChangeUsual(place) ==
    /\ ~picked /\ usual # place
    /\ usual' = place
    /\ UNCHANGED <<start, picked, pick, lock, net, waits, asks, chat, known, lost>>

Read(found) ==
    /\ ~picked /\ start # found
    /\ start' = found
    /\ UNCHANGED <<usual, picked, pick, lock, net, waits, asks, chat, known, lost>>

Pick(place) ==
    /\ ~known /\ lock = "open" /\ waits = {}
    /\ pick' = place /\ picked' = TRUE /\ start' = "unread" /\ usual' = "folder"
    /\ UNCHANGED <<lock, net, waits, asks, chat, known, lost>>

Ask ==
    /\ ~known /\ asks < 3 /\ Shown # "unread"
    /\ asks' = asks + 1
    /\ pick' \in IF picked /\ lock = "open" THEN Places ELSE {Shown}
    /\ picked' = TRUE /\ start' = "unread" /\ usual' = "folder"
    /\ net' = net \cup {[id |-> asks + 1, place |-> pick',
                         missesUsual |-> /\ ~picked /\ usual = "own"
                                         /\ start # "none" /\ pick' # "own"]}
    /\ waits' = waits \cup {asks + 1}
    /\ lock' = IF lock = "unsure" THEN "unsure" ELSE "asked"
    /\ UNCHANGED <<chat, known, lost>>

Made(request) ==
    /\ request \in net
    /\ net' = net \ {request}
    /\ chat' = IF chat = "none" THEN request.place ELSE chat
    /\ \/ known' = (known \/ request.id \in waits) /\ waits' = waits \ {request.id}
       \/ UNCHANGED <<known, waits>>
    /\ UNCHANGED <<usual, start, picked, pick, lock, asks, lost>>

Refused(request) ==
    /\ request \in net /\ chat = "none"
    /\ net' = net \ {request}
    /\ \/ /\ request.id \in waits
          /\ waits' = waits \ {request.id}
          /\ lock' = IF lock = "asked" /\ waits' = {} THEN "open" ELSE lock
       \/ UNCHANGED <<waits, lock>>
    /\ UNCHANGED <<usual, start, picked, pick, asks, chat, known, lost>>

GiveUp(id) ==
    /\ id \in waits
    /\ waits' = waits \ {id}
    /\ lock' = "unsure" /\ lost' = TRUE
    /\ UNCHANGED <<usual, start, picked, pick, net, asks, chat, known>>

Restart ==
    /\ ~known
    /\ start' = "unread"
    /\ waits' = {}
    /\ lock' = IF waits = {} THEN lock ELSE "unsure"
    /\ lost' = (lost \/ waits # {})
    /\ UNCHANGED <<usual, picked, pick, net, asks, chat, known>>

Learn ==
    /\ chat # "none" /\ ~known
    /\ known' = TRUE
    /\ UNCHANGED <<usual, start, picked, pick, lock, net, waits, asks, chat, lost>>

Next ==
    \/ \E place \in {"folder", "own"}: ChangeUsual(place)
    \/ \E found \in {"none", "branch"}: Read(found)
    \/ \E place \in Places: Pick(place)
    \/ Ask
    \/ \E request \in net: Made(request) \/ Refused(request)
    \/ \E id \in waits: GiveUp(id)
    \/ Restart
    \/ Learn

Spec == Init /\ [][Next]_vars

ChatIsWhereShown == chat # "none" => chat = Shown
OnePlaceAsked == \A request \in net: request.place = Shown
StartsInUsualPlace == \A request \in net: ~request.missesUsual
LockHasReason ==
    /\ lock = "asked" => waits # {} \/ chat # "none"
    /\ lock = "unsure" => lost
=============================================================================
