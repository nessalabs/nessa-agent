---- MODULE ProviderSlot ----
EXTENDS Naturals, FiniteSets

CONSTANTS MaxVersion, MaxSource

VARIABLES version, source, access, slot, calls, landed
vars == <<version, source, access, slot, calls, landed>>

Closed == [state |-> "Closed", ver |-> 0, src |-> 0]

Init ==
  /\ version = 1 /\ source = 1 /\ access = TRUE
  /\ slot = Closed
  /\ calls = {}
  /\ landed = {}

Open ==
  /\ access
  /\ slot.state = "Closed"
  /\ slot' = [state |-> "Shown", ver |-> version, src |-> source]
  /\ UNCHANGED <<version, source, access, calls, landed>>

Close ==
  /\ slot.state = "Shown"
  /\ slot' = Closed
  /\ UNCHANGED <<version, source, access, calls, landed>>

Act ==
  /\ slot.state = "Shown"
  /\ Cardinality(calls) < 2
  /\ calls' = calls \cup {[ver |-> slot.ver, src |-> slot.src]}
  /\ UNCHANGED <<version, source, access, slot, landed>>

Admit(c) == c.ver = version /\ c.src = source /\ access

Dispatch ==
  \E c \in calls:
    /\ calls' = calls \ {c}
    /\ landed' = IF Admit(c)
                  THEN landed \cup {[stale |-> ~(c.ver = version /\ c.src = source), ok |-> access]}
                  ELSE landed
    /\ UNCHANGED <<version, source, access, slot>>

ProviderChange ==
  /\ version < MaxVersion
  /\ version' = version + 1
  /\ slot' = IF slot.state = "Shown" THEN Closed ELSE slot
  /\ UNCHANGED <<source, access, calls, landed>>

SwitchSource ==
  /\ source < MaxSource
  /\ source' = source + 1
  /\ slot' = Closed
  /\ UNCHANGED <<version, access, calls, landed>>

Revoke ==
  /\ access /\ access' = FALSE
  /\ slot' = Closed
  /\ UNCHANGED <<version, source, calls, landed>>

Regrant ==
  /\ ~access /\ access' = TRUE
  /\ UNCHANGED <<version, source, slot, calls, landed>>

Next == Open \/ Close \/ Act \/ Dispatch \/ ProviderChange \/ SwitchSource \/ Revoke \/ Regrant

Spec == Init /\ [][Next]_vars

ShownIsCurrent == slot.state = "Shown" => slot.ver = version /\ slot.src = source

ShownOnlyWithAccess == slot.state = "Shown" => access

LandedWasPermitted == \A l \in landed: l.ok

LandedWasCurrent == \A l \in landed: ~l.stale
====
