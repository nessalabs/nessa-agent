---- MODULE PermissionGrantGuide ----
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS Perms, MaxAttempt, MaxInFlight

VARIABLES latest, guide, granted, inFlight, drag, evidence, drops, shown
vars == <<latest, guide, granted, inFlight, drag, evidence, drops>>
all == <<vars, shown>>

Closed == [st |-> "Closed", attempt |-> 0, perm |-> "none", hand |-> "Resting", settings |-> FALSE, over |-> FALSE]
NoDrag == [of |-> 0, perm |-> "none"]

Guiding(a, p) == [st |-> "Guiding", attempt |-> a, perm |-> p, hand |-> "Resting", settings |-> FALSE, over |-> FALSE]
Granted(a, p) == [st |-> "Granted", attempt |-> a, perm |-> p, hand |-> "Resting", settings |-> FALSE, over |-> FALSE]

View(g) == <<g.st, g.attempt, g.hand, g.over>>

Init ==
  /\ latest = 0
  /\ guide = Closed
  /\ granted = [p \in Perms |-> FALSE]
  /\ inFlight = {}
  /\ drag = NoDrag
  /\ evidence = {}
  /\ drops = {}
  /\ shown = View(Closed)

Current(a) == guide.st = "Guiding" /\ guide.attempt = a

Open(p) ==
  /\ latest < MaxAttempt
  /\ latest' = latest + 1
  /\ IF granted[p]
       THEN /\ guide' = Granted(latest + 1, p)
            /\ evidence' = evidence \cup {latest + 1}
       ELSE /\ guide' = Guiding(latest + 1, p)
            /\ UNCHANGED evidence
  /\ UNCHANGED <<granted, inFlight, drag, drops>>

AskProbe ==
  /\ guide.st = "Guiding"
  /\ Cardinality(inFlight) < MaxInFlight
  /\ inFlight' = inFlight \cup {[kind |-> "probe", attempt |-> guide.attempt, value |-> granted[guide.perm]]}
  /\ UNCHANGED <<latest, guide, granted, drag, evidence, drops>>

AskSettings(seen) ==
  /\ guide.st = "Guiding"
  /\ Cardinality(inFlight) < MaxInFlight
  /\ inFlight' = inFlight \cup {[kind |-> "settings", attempt |-> guide.attempt, value |-> seen]}
  /\ UNCHANGED <<latest, guide, granted, drag, evidence, drops>>

AskSettle ==
  /\ (guide.st = "Granted" \/ (guide.st = "Guiding" /\ guide.hand = "Dropped"))
  /\ Cardinality(inFlight) < MaxInFlight
  /\ inFlight' = inFlight \cup {[kind |-> "settle", attempt |-> guide.attempt, value |-> TRUE]}
  /\ UNCHANGED <<latest, guide, granted, drag, evidence, drops>>

Deliver(m) ==
  /\ m \in inFlight
  /\ inFlight' = inFlight \ {m}
  /\ IF m.kind = "probe" /\ Current(m.attempt) /\ m.value
       THEN /\ guide' = Granted(m.attempt, guide.perm)
            /\ evidence' = evidence \cup {m.attempt}
       ELSE IF m.kind = "settings" /\ Current(m.attempt)
         THEN /\ guide' = [guide EXCEPT !.settings = m.value, !.over = guide.over /\ m.value]
              /\ UNCHANGED evidence
       ELSE IF m.kind = "settle" /\ guide.attempt = m.attempt
               /\ (guide.st = "Granted" \/ (guide.st = "Guiding" /\ guide.hand = "Dropped"))
         THEN /\ guide' = Closed
              /\ UNCHANGED evidence
       ELSE UNCHANGED <<guide, evidence>>
  /\ UNCHANGED <<latest, granted, drag, drops>>

BeginDrag ==
  /\ guide.st = "Guiding"
  /\ drag.of = 0
  /\ guide.hand # "Dragging"
  /\ drag' = [of |-> guide.attempt, perm |-> guide.perm]
  /\ guide' = [guide EXCEPT !.hand = "Dragging", !.over = FALSE]
  /\ UNCHANGED <<latest, granted, inFlight, evidence, drops>>

MoveDrag(over) ==
  /\ drag.of # 0
  /\ IF Current(drag.of) /\ guide.hand = "Dragging"
       THEN guide' = [guide EXCEPT !.over = over /\ guide.settings]
       ELSE UNCHANGED guide
  /\ UNCHANGED <<latest, granted, inFlight, drag, evidence, drops>>

LetGo ==
  /\ drag.of # 0
  /\ Current(drag.of)
  /\ guide.hand = "Dragging"
  /\ guide' = [guide EXCEPT !.hand = "Resting", !.over = FALSE]
  /\ UNCHANGED <<latest, granted, inFlight, drag, evidence, drops>>

EndDrag(accepted, onList) ==
  /\ drag.of # 0
  /\ drag' = NoDrag
  /\ granted' = IF accepted /\ onList THEN [granted EXCEPT ![drag.perm] = TRUE] ELSE granted
  /\ drops' = IF accepted /\ onList THEN drops \cup {drag.of} ELSE drops
  /\ IF Current(drag.of) /\ guide.hand # "Dropped"
       THEN guide' = [guide EXCEPT !.hand = IF accepted /\ onList /\ guide.settings THEN "Dropped" ELSE "Resting", !.over = FALSE]
       ELSE UNCHANGED guide
  /\ UNCHANGED <<latest, inFlight, evidence>>

Revoke(p) ==
  /\ granted[p]
  /\ granted' = [granted EXCEPT ![p] = FALSE]
  /\ UNCHANGED <<latest, guide, inFlight, drag, evidence, drops>>

Close ==
  /\ guide.st # "Closed"
  /\ guide' = Closed
  /\ UNCHANGED <<latest, granted, inFlight, drag, evidence, drops>>

Next ==
  \/ \E p \in Perms : Open(p)
  \/ AskProbe
  \/ \E seen \in BOOLEAN : AskSettings(seen)
  \/ AskSettle
  \/ \E m \in inFlight : Deliver(m)
  \/ BeginDrag
  \/ \E over \in BOOLEAN : MoveDrag(over)
  \/ LetGo
  \/ \E accepted, onList \in BOOLEAN : EndDrag(accepted, onList)
  \/ \E p \in Perms : Revoke(p)
  \/ Close

Commit ==
  /\ Next
  /\ shown' = View(guide')

Spec == Init /\ [][Commit]_all

Sym == Permutations(Perms)

GuideIsLatest == guide.st # "Closed" => guide.attempt = latest
GrantedHasEvidence == guide.st = "Granted" => guide.attempt \in evidence
HotOnlyWhileDragging == guide.over => guide.st = "Guiding" /\ guide.hand = "Dragging" /\ guide.settings
DroppedOnlyFromItsDrop == guide.hand = "Dropped" => guide.st = "Guiding" /\ guide.attempt \in drops
SettleOnlyForADoneGuide == \A m \in inFlight : m.kind = "settle" => m.attempt \in evidence \cup drops
ShownIsTheLatest == shown = View(guide)
====
