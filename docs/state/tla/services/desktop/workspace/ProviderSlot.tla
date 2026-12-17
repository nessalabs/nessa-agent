---- MODULE ProviderSlot ----
EXTENDS Naturals, FiniteSets

CONSTANTS MaxVersion, MaxSource, Tools, Targets

VARIABLES version, source, access, slot, asks, sent
vars == <<version, source, access, slot, asks, sent>>

Closed == [state |-> "Closed", ver |-> 0, src |-> 0]
Writes == {"comment", "react"}

Init ==
  /\ version = 1 /\ source = 1 /\ access = TRUE
  /\ slot = Closed
  /\ asks = {}
  /\ sent = {}

Open ==
  /\ access
  /\ slot.state = "Closed"
  /\ slot' = [state |-> "Shown", ver |-> version, src |-> source]
  /\ UNCHANGED <<version, source, access, asks, sent>>

Close ==
  /\ slot.state = "Shown"
  /\ slot' = Closed
  /\ UNCHANGED <<version, source, access, asks, sent>>

Ask ==
  /\ slot.state = "Shown"
  /\ asks = {} /\ sent = {}
  /\ \E tool \in Tools, target \in Targets:
       asks' = {[tool |-> tool, target |-> target, src |-> slot.src, ver |-> slot.ver]}
  /\ UNCHANGED <<version, source, access, slot, sent>>

Admit(a) == a.tool \in Writes /\ a.src = source /\ slot.state = "Shown" /\ access

Admission ==
  \E a \in asks:
    /\ asks' = asks \ {a}
    /\ sent' = IF Admit(a)
                 THEN sent \cup {[tool |-> a.tool, target |-> "own", src |-> a.src,
                                  atSource |-> source, granted |-> access]}
                 ELSE sent
    /\ UNCHANGED <<version, source, access, slot>>

ProviderApply ==
  \E s \in sent:
    /\ sent' = sent \ {s}
    /\ version < MaxVersion
    /\ version' = version + 1
    /\ slot' = IF slot.state = "Shown" THEN [slot EXCEPT !.ver = version + 1] ELSE slot
    /\ UNCHANGED <<source, access, asks>>

ProviderChange ==
  /\ version < MaxVersion
  /\ version' = version + 1
  /\ slot' = IF slot.state = "Shown" THEN [slot EXCEPT !.ver = version + 1] ELSE slot
  /\ UNCHANGED <<source, access, asks, sent>>

SwitchSource ==
  /\ source < MaxSource
  /\ source' = source + 1
  /\ slot' = Closed
  /\ UNCHANGED <<version, access, asks, sent>>

Revoke ==
  /\ access /\ access' = FALSE
  /\ slot' = Closed
  /\ UNCHANGED <<version, source, asks, sent>>

Regrant ==
  /\ ~access /\ access' = TRUE
  /\ UNCHANGED <<version, source, slot, asks, sent>>

Next == Open \/ Close \/ Ask \/ Admission \/ ProviderApply \/ ProviderChange
        \/ SwitchSource \/ Revoke \/ Regrant

Spec == Init /\ [][Next]_vars

ShownIsCurrent == slot.state = "Shown" => slot.ver = version /\ slot.src = source

ShownOnlyWithAccess == slot.state = "Shown" => access

SentOnlyWrites == \A s \in sent: s.tool \in Writes

SentToItsOwnIssue == \A s \in sent: s.target = "own"

SentWithinGrant == \A s \in sent: s.granted /\ s.src = s.atSource
====
