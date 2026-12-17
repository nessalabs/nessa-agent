---- MODULE ProviderReactions ----
EXTENDS Naturals, FiniteSets

CONSTANTS MaxToggles, MaxRestarts

VARIABLES desired, shown, actual, flight, effects, known, owed, toggles, sends, restarts
vars == <<desired, shown, actual, flight, effects, known, owed, toggles, sends, restarts>>

Init ==
  /\ desired = FALSE
  /\ shown = FALSE
  /\ actual = FALSE
  /\ flight = {}
  /\ effects = {}
  /\ known = TRUE
  /\ owed = FALSE
  /\ toggles = 0
  /\ sends = 0
  /\ restarts = 0

Toggle ==
  /\ toggles < MaxToggles
  /\ desired' = ~desired
  /\ toggles' = toggles + 1
  /\ owed' = TRUE
  /\ UNCHANGED <<shown, actual, flight, effects, known, sends, restarts>>

Send ==
  /\ known /\ owed /\ flight = {} /\ sends <= MaxToggles
  /\ flight' = {[on |-> desired, landed |-> FALSE]}
  /\ effects' = effects \cup {[on |-> desired, orphan |-> FALSE]}
  /\ owed' = FALSE
  /\ sends' = sends + 1
  /\ UNCHANGED <<desired, shown, actual, known, toggles, restarts>>

Apply ==
  \E e \in effects:
    /\ actual' = e.on
    /\ effects' = effects \ {e}
    /\ flight' = IF e.orphan THEN flight ELSE {[m EXCEPT !.landed = TRUE] : m \in flight}
    /\ known' = IF e.orphan THEN FALSE ELSE known
    /\ UNCHANGED <<desired, shown, owed, toggles, sends, restarts>>

Reply ==
  \E m \in flight:
    /\ m.landed
    /\ shown' = m.on
    /\ flight' = {}
    /\ UNCHANGED <<desired, actual, effects, known, owed, toggles, sends, restarts>>

Orphaned == {[e EXCEPT !.orphan = TRUE] : e \in effects}

Vanish ==
  /\ flight # {}
  /\ flight' = {}
  /\ effects' = Orphaned
  /\ known' = FALSE
  /\ UNCHANGED <<desired, shown, actual, owed, toggles, sends, restarts>>

Restart ==
  /\ restarts < MaxRestarts
  /\ restarts' = restarts + 1
  /\ flight' = {}
  /\ effects' = Orphaned
  /\ known' = FALSE
  /\ UNCHANGED <<desired, shown, actual, owed, toggles, sends>>

Read ==
  /\ ~known /\ flight = {}
  /\ known' = TRUE
  /\ shown' = actual
  /\ UNCHANGED <<desired, actual, flight, effects, owed, toggles, sends, restarts>>

Next == Toggle \/ Send \/ Apply \/ Reply \/ Vanish \/ Restart \/ Read

Spec == Init /\ [][Next]_vars

OneWriteAtATime == Cardinality(flight) <= 1

NoAutoResend == sends <= toggles

KnownIsTrue ==
  (known /\ flight = {} /\ \A e \in effects: ~e.orphan) => shown = actual

====
