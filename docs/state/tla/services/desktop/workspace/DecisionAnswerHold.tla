---- MODULE DecisionAnswerHold ----
EXTENDS Naturals, FiniteSets, Sequences

CONSTANTS Asks, Holds

VARIABLES gw, list, next, pill, heldFor, hold, timer, undone, released, stale, flight, counted
vars == <<gw, list, next, pill, heldFor, hold, timer, undone, released, stale, flight, counted>>

AskIds == 0..Asks

Init ==
  /\ gw = 0 /\ list = 0 /\ next = 1
  /\ pill = "idle" /\ heldFor = 0 /\ hold = 0
  /\ timer = FALSE /\ undone = {} /\ released = {} /\ stale = {}
  /\ flight = <<>>
  /\ counted = {}

NewAsk ==
  /\ next <= Asks
  /\ gw' = next /\ next' = next + 1
  /\ UNCHANGED <<list, pill, heldFor, hold, timer, undone, released, stale, flight, counted>>

AskLeaves ==
  /\ gw # 0 /\ gw' = 0
  /\ UNCHANGED <<list, next, pill, heldFor, hold, timer, undone, released, stale, flight, counted>>

ListCatchesUp ==
  /\ list # gw /\ list' = gw
  /\ UNCHANGED <<gw, next, pill, heldFor, hold, timer, undone, released, stale, flight, counted>>

Hold ==
  /\ pill = "idle" /\ ~timer /\ list # 0 /\ hold < Holds /\ Len(flight) = 0
  /\ pill' = "held" /\ timer' = TRUE /\ heldFor' = list /\ hold' = hold + 1
  /\ UNCHANGED <<gw, list, next, undone, released, stale, flight, counted>>

Undo ==
  /\ pill = "held"
  /\ pill' = "idle" /\ undone' = undone \cup {hold}
  /\ timer' = FALSE
  /\ UNCHANGED <<gw, list, next, heldFor, hold, released, stale, flight, counted>>

Release ==
  /\ timer /\ timer' = FALSE
  /\ IF list # heldFor
       THEN /\ pill' = "idle"
            /\ UNCHANGED <<released, stale, flight>>
       ELSE /\ pill' = "sending"
            /\ released' = released \cup {hold}
            /\ stale' = IF list # heldFor THEN stale \cup {hold} ELSE stale
            /\ flight' = Append(flight, <<hold, heldFor>>)
  /\ UNCHANGED <<gw, list, next, heldFor, hold, undone, counted>>

Deliver ==
  /\ Len(flight) > 0
  /\ LET m == Head(flight) IN
       /\ flight' = Tail(flight)
       /\ IF gw # 0 /\ gw = m[2]
            THEN /\ counted' = counted \cup {<<m[1], m[2], gw>>}
                 /\ gw' = 0
            ELSE UNCHANGED <<counted, gw>>
  /\ pill' = IF pill = "sending" THEN "idle" ELSE pill
  /\ UNCHANGED <<list, next, heldFor, hold, timer, undone, released, stale>>

Next == NewAsk \/ AskLeaves \/ ListCatchesUp \/ Hold \/ Undo \/ Release \/ Deliver

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ gw \in AskIds /\ list \in AskIds /\ heldFor \in AskIds
  /\ pill \in {"idle", "held", "sending"}
  /\ hold \in 0..Holds

NoSendAfterUndo == released \cap undone = {}

NoStaleRelease == stale = {}

AnsweredOwnAsk == \A c \in counted : c[2] = c[3]

AnsweredOnce == \A a \in 1..Asks : Cardinality({c \in counted : c[3] = a}) <= 1

OneFlight == Len(flight) <= 1
====
