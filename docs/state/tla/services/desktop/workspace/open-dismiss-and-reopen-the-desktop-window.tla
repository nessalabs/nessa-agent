---- MODULE DesktopWindowOrdering ----
EXTENDS Naturals, FiniteSets, Sequences
VARIABLES stage, dock, shown, focus, tray, hasDock, quit, hideSucceeded
VARIABLES mode, r
legacy == <<stage, dock, shown, focus, tray, hasDock, quit, hideSucceeded>>
vars == <<legacy, mode, r>>
LegacyInit == /\ stage = "Idle" /\ dock = FALSE /\ shown = FALSE /\ focus = FALSE /\ tray \in BOOLEAN /\ hasDock \in BOOLEAN /\ quit = FALSE /\ hideSucceeded = FALSE
Open == /\ stage = "Idle" /\ ~quit /\ dock' = TRUE /\ stage' = "Showing" /\ focus' = FALSE /\ UNCHANGED <<shown,tray,hasDock,quit,hideSucceeded>>
Show == /\ stage = "Showing" /\ dock /\ shown' = TRUE /\ stage' = "Focusing" /\ UNCHANGED <<dock,focus,tray,hasDock,quit,hideSucceeded>>
ShowFails == /\ stage = "Showing" /\ stage' = "Idle" /\ UNCHANGED <<dock,shown,focus,tray,hasDock,quit,hideSucceeded>>
Focus == /\ stage = "Focusing" /\ dock /\ shown /\ focus' = TRUE /\ stage' = "Idle" /\ UNCHANGED <<dock,shown,tray,hasDock,quit,hideSucceeded>>
Close == /\ stage = "Idle" /\ ~quit /\ focus' = FALSE /\ stage' = (IF tray \/ hasDock THEN "Hiding" ELSE "Quit") /\ quit' = ~(tray \/ hasDock) /\ UNCHANGED <<dock,shown,tray,hasDock,hideSucceeded>>
Hide == /\ stage = "Hiding" /\ shown' = FALSE /\ hideSucceeded' = TRUE /\ stage' = (IF tray THEN "RemoveDock" ELSE "Idle") /\ UNCHANGED <<dock,focus,tray,hasDock,quit>>
HideFails == /\ stage = "Hiding" /\ hideSucceeded' = FALSE /\ stage' = "Idle" /\ UNCHANGED <<dock,shown,focus,tray,hasDock,quit>>
RemoveDock == /\ stage = "RemoveDock" /\ hideSucceeded /\ ~shown /\ dock' = FALSE /\ stage' = "Idle" /\ UNCHANGED <<shown,focus,tray,hasDock,quit,hideSucceeded>>
LegacyNext == Open \/ Show \/ ShowFails \/ Focus \/ Close \/ Hide \/ HideFails \/ RemoveDock
DockBeforeFocus == focus => dock /\ shown
ReopenOrQuit == quit => ~tray /\ ~hasDock
DockRemovalAfterHide == stage = "RemoveDock" => hideSucceeded /\ ~shown
DockBeforeShow == stage \in {"Showing","Focusing"} => dock

Scope(doc, opened) == [doc |-> doc, opened |-> opened]
First == Scope(1, 1)
Token(scope, id) == [scope |-> scope, id |-> id]
NoToken == Token(Scope(0, 0), 0)
Flight(scope, ordinal) == Token(scope, IF scope = First THEN ordinal ELSE ordinal - 1)
None == "None"
RefineInit ==
    r = [scope |-> First, renderer |-> First, phase |-> "Open", id |-> 0,
         pending |-> NoToken, prepared |-> NoToken, replies |-> {}, retired |-> FALSE,
         physical |-> IF mode = "Capture" THEN "Live" ELSE "Clear",
         result |-> mode = "Final", write |-> None, used |-> NoToken, hidden |-> FALSE,
         conflict |-> None, lateGrant |-> FALSE, admission |-> None,
         requested |-> FALSE, captureProved |-> FALSE,
         preparedLate |-> FALSE, finalBeforeHide |-> FALSE, earlyAdmission |-> FALSE,
         grantRetiredFinal |-> FALSE, finalAfterGrant |-> FALSE,
         acceptedSender |-> 0, refusedOldSender |-> FALSE, hideIssued |-> FALSE]

Init ==
    \/ /\ mode = "Legacy" /\ LegacyInit /\ r = None
    \/ /\ mode \in {"Idle", "Permission", "Capture", "Final", "Stale"}
       /\ LegacyInit /\ tray /\ hasDock /\ RefineInit

NativeClose ==
    /\ r.phase = "Open" \/ (mode = "Stale" /\ r.phase = "Failed")
    /\ IF mode = "Stale" THEN r.id < 2 ELSE r.id = 0
    /\ r' = [r EXCEPT !.used = NoToken, !.acceptedSender = 0, !.hideIssued = FALSE,
                       !.phase = "Waiting", !.id = @ + 1,
                       !.pending = Flight(r.scope, r.id + 1)]

AdmitPermission ==
    /\ mode = "Permission"
    /\ r.phase = "Waiting" /\ r.prepared = NoToken
    /\ r.physical = "Clear" /\ r.conflict = None
    /\ r' = [r EXCEPT !.physical = "Pending", !.conflict = "Asked", !.requested = TRUE]

LosePrepare(reason) ==
    /\ r.phase = "Waiting"
    /\ r.id = 1 /\ r.conflict \in {None, "Asked"}
    /\ reason = "Timeout" \/ r.prepared = NoToken
    /\ (mode = "Idle" /\ reason \in {"Missing", "DeliveryError", "Timeout"})
       \/ (mode = "Stale" /\ reason = "Timeout" /\ r.replies # {})
       \/ (mode = "Permission" /\ reason = "Timeout" /\ r.physical \in {"Canceled", "Draining"})
    /\ r' = [r EXCEPT !.phase = "Failed", !.pending = NoToken, !.conflict = reason]

DeliverPrepare ==
    /\ r.phase \in {"Waiting", "Failed"} /\ r.id > 0
    /\ r.conflict \notin {"Missing", "DeliveryError"}
    /\ r.renderer = r.scope
    /\ LET token == Flight(r.scope, r.id) IN
       /\ r.pending = token \/ (r.phase = "Failed" /\ r.conflict = "Timeout" /\ r.id = 1)
       /\ r.prepared # token
       /\ r' = [r EXCEPT !.prepared = token, !.retired = TRUE,
                          !.preparedLate = (r.phase = "Failed"),
                          !.physical = CASE @ = "Pending" -> "Canceled"
                                         [] @ = "Live" -> "Draining"
                                         [] OTHER -> @]

GrantLate ==
    /\ r.physical = "Canceled"
    /\ r' = [r EXCEPT !.physical = "Draining", !.lateGrant = TRUE]

PermissionTerminal ==
    /\ r.physical = "Canceled"
    /\ r' = [r EXCEPT !.physical = "Clear", !.captureProved = TRUE]

ConfirmExactStop ==
    /\ r.physical = "Draining"
    /\ r' = [r EXCEPT !.physical = "Clear", !.captureProved = TRUE]

MakeAck ==
    /\ r.prepared # NoToken /\ r.retired /\ r.physical = "Clear"
    /\ r.prepared \notin r.replies
    /\ r' = [r EXCEPT !.replies = @ \cup {r.prepared}]

PayloadIsCurrent(reply) ==
    /\ r.phase = "Waiting"
    /\ reply.id = r.pending.id
    /\ reply.scope.doc = r.scope.doc
    /\ reply.scope.opened = r.scope.opened

FinishAck(reply, sender, hideOK) ==
    /\ reply \in r.replies /\ PayloadIsCurrent(reply) /\ sender = r.scope.doc
    /\ r' = [r EXCEPT !.phase = IF hideOK THEN "Hidden" ELSE "Failed",
                      !.used = reply, !.pending = NoToken, !.hidden = hideOK,
                      !.acceptedSender = sender, !.hideIssued = TRUE]

RefuseOldSender(reply) ==
    /\ mode = "Stale" /\ r.scope.doc = 2 /\ reply \in r.replies
    /\ PayloadIsCurrent(reply) /\ ~r.refusedOldSender
    /\ r' = [r EXCEPT !.refusedOldSender = TRUE]

ReceiveFinal ==
    /\ r.result /\ r.write = None
    /\ r' = [r EXCEPT !.result = FALSE,
                       !.finalBeforeHide = ~r.hidden,
                       !.finalAfterGrant = r.scope # First /\ r.renderer = r.scope,
                       !.write = IF r.retired THEN "Discarded" ELSE
                                     IF r.id > 0 THEN "AfterClick" ELSE "BeforeClick"]

ReplaceBoundary(which) ==
    /\ r.scope = First /\ r.id = 1
    /\ IF mode = "Stale" THEN r.phase = "Waiting" /\ r.replies # {}
           ELSE IF mode = "Permission" THEN r.physical # "Clear" /\
                ((which = "Reload" /\ r.phase = "Failed") \/
                 (which = "Reopen" /\ r.phase = "Waiting" /\ r.prepared # NoToken))
           ELSE (mode \in {"Idle", "Final"} /\ r.phase \in {"Hidden", "Failed"}) \/
                (mode = "Final" /\ which = "Reopen" /\ r.phase = "Waiting" /\ r.prepared = NoToken)
    /\ r' = [r EXCEPT !.scope = IF which = "Reload" THEN Scope(2, 1) ELSE Scope(1, 2),
                       !.phase = "Open", !.pending = NoToken, !.used = NoToken, !.hidden = FALSE,
                       !.acceptedSender = 0, !.hideIssued = FALSE,
                       !.conflict = which]

GrantOpen ==
    /\ r.phase = "Open" /\ r.renderer # r.scope /\ r.physical = "Clear"
    /\ r' = [r EXCEPT !.renderer = r.scope, !.retired = FALSE, !.result = FALSE,
                       !.grantRetiredFinal = r.result /\ r.prepared = NoToken,
                       !.prepared = NoToken]

TryNewAdmission ==
    /\ mode \in {"Stale", "Permission"} /\ r.admission = None /\ r.id = 1
    /\ mode = "Permission" => r.scope # First /\ r.physical # "Clear"
    /\ r.retired \/ r.scope # First
    /\ LET admitted == ~r.retired /\ r.renderer = r.scope IN
       r' = [r EXCEPT !.admission = IF admitted THEN "Fresh" ELSE "Refused",
                      !.earlyAdmission = admitted /\ (r.retired \/ r.renderer # r.scope)]

RefineNext ==
    \/ NativeClose \/ AdmitPermission \/ DeliverPrepare \/ GrantLate \/ PermissionTerminal
    \/ ConfirmExactStop \/ MakeAck \/ ReceiveFinal \/ GrantOpen
    \/ TryNewAdmission
    \/ \E reason \in {"Missing", "DeliveryError", "Timeout"} : LosePrepare(reason)
    \/ \E reply \in r.replies :
       \/ RefuseOldSender(reply)
       \/ \E sender \in 1..r.scope.doc, hideOK \in BOOLEAN : FinishAck(reply, sender, hideOK)
    \/ \E which \in {"Reopen", "Reload"} : ReplaceBoundary(which)

Next ==
    /\ UNCHANGED mode
    /\ IF mode = "Legacy" THEN LegacyNext /\ UNCHANGED r ELSE RefineNext /\ UNCHANGED legacy

HideNeedsLiveAck ==
    mode # "Legacy" /\ r.hideIssued =>
       /\ r.used \in r.replies
       /\ r.used = Flight(r.scope, r.id)

AckNeedsPhysicalClear == mode # "Legacy" /\ r.replies # {} => r.physical = "Clear"
HideNeedsRetiredRenderer ==
    mode # "Legacy" /\ r.hideIssued =>
       r.retired /\ r.prepared = r.used /\ r.renderer = r.scope
HideNeedsNativeSender ==
    mode # "Legacy" /\ r.hideIssued => r.acceptedSender = r.scope.doc
NoDeferredHide ==
    mode # "Legacy" /\ r.used # NoToken =>
       r.hideIssued /\ r.phase \in {"Hidden", "Failed"} /\ r.pending = NoToken
NoRetiredWrite == mode # "Legacy" => r.write # "AfterRetirement"
NoEarlyReadmission == mode # "Legacy" => ~r.earlyAdmission
PermissionClearRequiresProof ==
    mode = "Permission" /\ r.requested /\ r.physical = "Clear" => r.captureProved
ReplacementGrantRequiresClear ==
    mode = "Permission" /\ r.scope # First /\ r.renderer = r.scope => r.physical = "Clear"
NoPriorFinalAfterOpenGrant == mode # "Legacy" => ~r.finalAfterGrant

NoIdleHideWitness == ~(mode = "Idle" /\ r.hidden)
NoLateGrantHideWitness == ~(mode = "Permission" /\ r.lateGrant /\ r.hidden)
NoCaptureHideWitness == ~(mode = "Capture" /\ r.hidden)
NoClickBeforeFinalWitness == ~(mode = "Final" /\ r.write = "AfterClick" /\ r.hidden)
NoDiscardedFinalWitness == ~(mode = "Final" /\ r.write = "Discarded" /\ r.finalBeforeHide /\ r.hidden)
NoTimeoutRetirementWitness == ~(mode = "Idle" /\ r.conflict = "Timeout" /\ r.preparedLate /\ r.retired)
NoReopenWitness == ~(mode = "Stale" /\ r.conflict = "Reopen" /\ r.renderer = r.scope /\ r.hidden)
NoReloadWitness == ~(mode = "Stale" /\ r.conflict = "Reload" /\ r.renderer = r.scope /\ r.hidden)
NoReadmissionWitness == ~(mode = "Stale" /\ r.admission = "Fresh")
NoTimeoutPendingWitness ==
    ~(mode = "Permission" /\ r.phase = "Failed" /\ r.physical = "Canceled")
NoReloadPendingWitness ==
    ~(mode = "Permission" /\ r.conflict = "Reload" /\ r.admission = "Refused" /\
      r.captureProved /\ r.renderer = r.scope)
NoReopenPendingWitness ==
    ~(mode = "Permission" /\ r.conflict = "Reopen" /\ r.admission = "Refused" /\
      r.captureProved /\ r.renderer = r.scope)
NoGrantRetiresFinalWitness ==
    ~(mode = "Final" /\ r.conflict = "Reopen" /\ r.grantRetiredFinal)

NoCurrentPayloadFromOldSenderWitness ==
    ~(mode = "Stale" /\ r.refusedOldSender /\ r.hideIssued /\ r.hidden)
NoHideFailureWitness ==
    ~(mode = "Idle" /\ r.hideIssued /\ r.phase = "Failed" /\ ~r.hidden)

Spec == Init /\ [][Next]_vars
====
