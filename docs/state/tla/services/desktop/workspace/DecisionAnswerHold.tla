---- MODULE DecisionAnswerHold ----
EXTENDS Naturals, FiniteSets, Sequences

CONSTANTS Asks, Holds

VARIABLES gw, list, next, pill, heldFor, hold, timer, undone, released, stale, flight, counted, typed, notes
vars == <<gw, list, next, pill, heldFor, hold, timer, undone, released, stale, flight, counted, typed, notes>>

AskIds == 0..Asks

Init ==
  /\ gw = 0 /\ list = 0 /\ next = 1
  /\ pill = "idle" /\ heldFor = 0 /\ hold = 0
  /\ timer = FALSE /\ undone = {} /\ released = {} /\ stale = {}
  /\ flight = <<>>
  /\ counted = {}
  /\ typed = 0 /\ notes = {}

NewAsk ==
  /\ next <= Asks
  /\ gw' = next /\ next' = next + 1
  /\ UNCHANGED <<list, pill, heldFor, hold, timer, undone, released, stale, flight, counted, typed, notes>>

AskLeaves ==
  /\ gw # 0 /\ gw' = 0
  /\ UNCHANGED <<list, next, pill, heldFor, hold, timer, undone, released, stale, flight, counted, typed, notes>>

ListCatchesUp ==
  /\ list # gw /\ list' = gw
  /\ UNCHANGED <<gw, next, pill, heldFor, hold, timer, undone, released, stale, flight, counted, typed, notes>>

Hold ==
  /\ pill = "idle" /\ ~timer /\ list # 0 /\ hold < Holds /\ Len(flight) = 0
  /\ pill' = "held" /\ timer' = TRUE /\ heldFor' = list /\ hold' = hold + 1
  /\ UNCHANGED <<gw, list, next, undone, released, stale, flight, counted, typed, notes>>

\* Tapping a letter opens the note field for the ask on screen; Esc closes
\* it with nothing sent. Only the first hold opens one, to keep the model
\* small: a later note goes the same way.
Type ==
  /\ pill = "idle" /\ ~timer /\ list # 0 /\ Len(flight) = 0 /\ hold = 0
  /\ pill' = "typing" /\ typed' = list
  /\ UNCHANGED <<gw, list, next, heldFor, hold, timer, undone, released, stale, flight, counted, notes>>

CloseNote ==
  /\ pill = "typing"
  /\ pill' = "idle" /\ typed' = 0
  /\ UNCHANGED <<gw, list, next, heldFor, hold, timer, undone, released, stale, flight, counted, notes>>

\* Enter holds the choice and its note for the ask the note was typed for,
\* whatever the list shows now.
HoldNote ==
  /\ pill = "typing" /\ hold < Holds
  /\ pill' = "held" /\ timer' = TRUE /\ heldFor' = typed /\ hold' = hold + 1
  /\ notes' = notes \cup {<<hold + 1, typed>>} /\ typed' = 0
  /\ UNCHANGED <<gw, list, next, undone, released, stale, flight, counted>>

Undo ==
  /\ pill = "held"
  /\ pill' = "idle" /\ undone' = undone \cup {hold}
  /\ timer' = FALSE
  /\ UNCHANGED <<gw, list, next, heldFor, hold, released, stale, flight, counted, typed, notes>>

Release ==
  /\ timer /\ timer' = FALSE
  /\ IF list # heldFor
       THEN /\ pill' = "idle"
            /\ UNCHANGED <<released, stale, flight>>
       ELSE /\ pill' = "sending"
            /\ released' = released \cup {hold}
            /\ stale' = IF list # heldFor THEN stale \cup {hold} ELSE stale
            /\ flight' = Append(flight, <<hold, heldFor>>)
  /\ UNCHANGED <<gw, list, next, heldFor, hold, undone, counted, typed, notes>>

Deliver ==
  /\ Len(flight) > 0
  /\ LET m == Head(flight) IN
       /\ flight' = Tail(flight)
       /\ IF gw # 0 /\ gw = m[2]
            THEN /\ counted' = counted \cup {<<m[1], m[2], gw>>}
                 /\ gw' = 0
            ELSE UNCHANGED <<counted, gw>>
  /\ pill' = IF pill = "sending" THEN "idle" ELSE pill
  /\ UNCHANGED <<list, next, heldFor, hold, timer, undone, released, stale, typed, notes>>

Next == NewAsk \/ AskLeaves \/ ListCatchesUp \/ Hold \/ Type \/ CloseNote \/ HoldNote \/ Undo \/ Release \/ Deliver

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ gw \in AskIds /\ list \in AskIds /\ heldFor \in AskIds
  /\ pill \in {"idle", "typing", "held", "sending"}
  /\ typed \in AskIds
  /\ hold \in 0..Holds

NoSendAfterUndo == released \cap undone = {}

NoStaleRelease == stale = {}

AnsweredOwnAsk == \A c \in counted : c[2] = c[3]

AnsweredOnce == \A a \in 1..Asks : Cardinality({c \in counted : c[3] = a}) <= 1

OneFlight == Len(flight) <= 1

\* A note reaches only the ask it was typed for.
NoteGoesToItsAsk == \A c \in counted, n \in notes : n[1] = c[1] => n[2] = c[3]
====
