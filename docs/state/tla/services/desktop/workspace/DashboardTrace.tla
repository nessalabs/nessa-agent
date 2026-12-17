---- MODULE DashboardTrace ----
\* The trace panel of one dashboard in the window.
\* shown is the list of traces, the last in front; full says the panel fills
\* the dashboard. present is the set of numbers the current file has: a click
\* can only reach a number the file draws. A replaced file arrives as one
\* event with its version and its numbers; the panel keeps the traces that
\* still exist, in order. Every change goes through Settle, which leaves full
\* size whenever nothing is shown, as nextSelection does.
EXTENDS Naturals, Sequences, FiniteSets, TLC

CONSTANTS Targets, MaxDepth, MaxVersion

VARIABLES shown, full, present, version, last
vars == <<shown, full, present, version, last>>

Init ==
  /\ shown = <<>> /\ full = FALSE
  /\ present \in SUBSET Targets /\ version = 0 /\ last = "none"

Top == shown[Len(shown)]

Settle(s, f, event) ==
  /\ shown' = s
  /\ full' = (f /\ Len(s) > 0)
  /\ last' = event
  /\ UNCHANGED <<present, version>>

Open(t) ==
  /\ t \in present
  /\ IF Len(shown) = 1 /\ Top = t
     THEN Settle(<<>>, full, "open")
     ELSE Settle(<<t>>, full, "open")

Follow(t) ==
  /\ t \in present
  /\ IF Len(shown) = 0 THEN Settle(<<t>>, full, "follow")
     ELSE IF Top = t THEN Settle(shown, full, "follow")
     ELSE /\ Len(shown) < MaxDepth
          /\ Settle(Append(shown, t), full, "follow")

Drill(t) ==
  /\ t \in present
  /\ Settle(<<t>>, TRUE, "drill")

Back == Settle(SubSeq(shown, 1, Len(shown) - 1), full, "back")

Close == Settle(<<>>, FALSE, "close")

Maximize == Settle(shown, TRUE, "maximize")

Restore == Settle(shown, FALSE, "restore")

Kept(s, p) ==
  LET F[i \in 0..Len(s)] ==
        IF i = 0 THEN <<>>
        ELSE LET k == F[i - 1]
             IN IF s[i] \in p /\ ~(Len(k) > 0 /\ k[Len(k)] = s[i])
                THEN Append(k, s[i]) ELSE k
  IN F[Len(s)]

Replaced(p) ==
  /\ version < MaxVersion
  /\ shown' = Kept(shown, p)
  /\ full' = (full /\ Len(Kept(shown, p)) > 0)
  /\ present' = p
  /\ version' = version + 1
  /\ last' = "replaced"

Next ==
  \/ \E t \in Targets : Open(t) \/ Follow(t) \/ Drill(t)
  \/ Back \/ Close \/ Maximize \/ Restore
  \/ \E p \in SUBSET Targets : Replaced(p)

\* The same trace never sits twice in a row.
NoRepeat == \A i \in 1..(Len(shown) - 1) : shown[i] # shown[i + 1]
\* The panel never fills the dashboard with nothing in it.
NeverFullEmpty == full => Len(shown) > 0
\* Every trace shown is a number the current file still has.
ShownExist == \A i \in 1..Len(shown) : shown[i] \in present
\* A drill shows only its target, at full size.
DrillFills == last = "drill" => (full /\ Len(shown) = 1)

Spec == Init /\ [][Next]_vars
====
