---- MODULE ProviderSlot ----
EXTENDS Naturals, FiniteSets

CONSTANTS MaxVersion, MaxSource, MaxPages, Tools, Issues

VARIABLES version, source, access, pages, slot, asks, sent
vars == <<version, source, access, pages, slot, asks, sent>>

Closed == [state |-> "Closed", ver |-> 0, src |-> 0, issue |-> "none", page |-> 0]
Writes == {"comment", "react"}

Init ==
  /\ version = 1 /\ source = 1 /\ access = TRUE /\ pages = 0
  /\ slot = Closed
  /\ asks = {}
  /\ sent = {}

Open ==
  /\ access
  /\ slot.state = "Closed"
  /\ pages < MaxPages
  /\ pages' = pages + 1
  /\ \E i \in Issues:
       slot' = [state |-> "Shown", ver |-> version, src |-> source, issue |-> i, page |-> pages + 1]
  /\ UNCHANGED <<version, source, access, asks, sent>>

Close ==
  /\ slot.state = "Shown"
  /\ slot' = Closed
  /\ UNCHANGED <<version, source, access, pages, asks, sent>>

Ask ==
  /\ slot.state = "Shown"
  /\ asks = {} /\ sent = {}
  /\ \E tool \in Tools, target \in Issues:
       asks' = {[tool |-> tool, target |-> target, src |-> slot.src, issue |-> slot.issue,
                 page |-> slot.page]}
  /\ UNCHANGED <<version, source, access, pages, slot, sent>>

Admit(a) == a.tool \in Writes /\ slot.state = "Shown" /\ a.page = slot.page

Admission ==
  \E a \in asks:
    /\ asks' = asks \ {a}
    /\ sent' = IF Admit(a)
                 THEN sent \cup {[tool |-> a.tool, target |-> a.issue, src |-> a.src,
                                  atSource |-> source, granted |-> access, page |-> a.page,
                                  livePage |-> slot.page, shownIssue |-> slot.issue]}
                 ELSE sent
    /\ UNCHANGED <<version, source, access, pages, slot>>

ProviderApply ==
  \E s \in sent:
    /\ sent' = sent \ {s}
    /\ version < MaxVersion
    /\ version' = version + 1
    /\ slot' = IF slot.state = "Shown" THEN [slot EXCEPT !.ver = version + 1] ELSE slot
    /\ UNCHANGED <<source, access, pages, asks>>

ProviderChange ==
  /\ version < MaxVersion
  /\ version' = version + 1
  /\ slot' = IF slot.state = "Shown" THEN [slot EXCEPT !.ver = version + 1] ELSE slot
  /\ UNCHANGED <<source, access, pages, asks, sent>>

SwitchSource ==
  /\ source < MaxSource
  /\ source' = source + 1
  /\ slot' = Closed
  /\ UNCHANGED <<version, access, pages, asks, sent>>

Revoke ==
  /\ access /\ access' = FALSE
  /\ slot' = Closed
  /\ UNCHANGED <<version, source, pages, asks, sent>>

Regrant ==
  /\ ~access /\ access' = TRUE
  /\ UNCHANGED <<version, source, pages, slot, asks, sent>>

Next == Open \/ Close \/ Ask \/ Admission \/ ProviderApply \/ ProviderChange
        \/ SwitchSource \/ Revoke \/ Regrant

Spec == Init /\ [][Next]_vars

ShownIsCurrent == slot.state = "Shown" => slot.ver = version /\ slot.src = source

ShownOnlyWithAccess == slot.state = "Shown" => access

SentOnlyWrites == \A s \in sent: s.tool \in Writes

SentToItsOwnIssue == \A s \in sent: s.target = s.shownIssue

SentFromLivePage == \A s \in sent: s.page = s.livePage

SentWithinGrant == \A s \in sent: s.granted /\ s.src = s.atSource
====
