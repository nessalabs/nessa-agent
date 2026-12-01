------------------------ MODULE DesktopCaptureLease ------------------------
EXTENDS Naturals

VARIABLES s, violations, confirmedStops

Talk == 1
Dictate == 2
Requests == {Talk, Dictate}
Handle(id) == id + 2
Handles == {Handle(id) : id \in Requests}
Slot(id, phase) == [id |-> id, phase |-> phase]
Free == Slot(0, "Free")
Kind(id) == IF id = Dictate /\ ~s.sameKind THEN "Dictate" ELSE "Talk"
Receipt(id) == <<id, Handle(id)>>
Result(state) ==
    IF state.result = "Sealed" /\ Receipt(Dictate) \in state.receipts
    THEN "FinalPending"
    ELSE state.result

Init ==
    /\ violations = {}
    /\ confirmedStops = {}
    /\ \E sameKind \in BOOLEAN:
       s = [slot |-> Free, admitted |-> {}, busy |-> {}, queued |-> {},
         permission |-> {}, pending |-> {}, denied |-> {}, retired |-> {},
         seen |-> {}, adopted |-> {}, live |-> {}, stopped |-> {}, receipts |-> {},
         replayStopped |-> FALSE, uncertain |-> FALSE,
         peer |-> {}, result |-> "None", writes |-> 0, busyPhase |-> "Free",
         sameKind |-> sameKind, writtenWithTalk |-> FALSE, writtenAfterTalkAck |-> FALSE,
         writePhase |-> "None", retiredAfterAck |-> FALSE, laterTalk |-> FALSE,
         staleAfterSuccessor |-> FALSE]

Reserve(id) ==
    /\ id \notin s.admitted
    /\ ~s.sameKind \/ id = Talk \/ Talk \in s.admitted
    /\ s.slot = Free
    /\ s' = [s EXCEPT !.slot = Slot(id, "Reserved"),
                     !.admitted = @ \cup {id}, !.permission = @ \cup {id},
                     !.pending = @ \cup {id},
                     !.laterTalk = @ \/ (id = Talk /\ Receipt(Dictate) \in s.receipts)]

RefuseBusy(id) ==
    /\ ~s.sameKind /\ id \notin s.admitted
    /\ s.slot # Free
    /\ s' = [s EXCEPT !.busy = @ \cup {id}, !.busyPhase = s.slot.phase]

Retire(id) ==
    /\ id \in s.admitted \ s.retired
    /\ s.slot.id = id \/ (Kind(id) = "Dictate" /\ Result(s) = "FinalPending")
    /\ s' = [s EXCEPT !.retired = @ \cup {id},
                     !.slot = CASE s.slot = Slot(id, "Reserved") -> Free
                                [] s.slot = Slot(id, "Owned") -> Slot(id, "Releasing")
                                [] OTHER -> @,
                     !.result = IF Kind(id) = "Dictate" THEN "Retired" ELSE @,
                     !.retiredAfterAck = @ \/ (Kind(id) = "Dictate" /\ Result(s) = "FinalPending")]

Deny(id) ==
    /\ id \in s.pending
    /\ LET matches == s.slot = Slot(id, "Reserved")
       IN s' = [s EXCEPT !.pending = @ \ {id}, !.denied = @ \cup {id},
                        !.slot = IF matches THEN Free ELSE @]

StopHandle(state, id) ==
    [state EXCEPT !.live = @ \ {id}, !.stopped = @ \cup {id},
                  !.replayStopped = @ \/ id \in state.stopped]

Grant(id) ==
    /\ id \in s.pending
    /\ LET delivered == [s EXCEPT !.pending = @ \ {id},
                                 !.seen = @ \cup {id}, !.live = @ \cup {id},
                                 !.staleAfterSuccessor = @ \/
                                     (s.sameKind /\ id = Talk /\ s.slot = Slot(Dictate, "Owned"))]
       IN IF s.slot = Slot(id, "Reserved")
          THEN s' = [delivered EXCEPT !.slot = Slot(id, "Owned"), !.adopted = @ \cup {id}]
          ELSE s' = StopHandle(delivered, id)

ReplayGrant(id) ==
    /\ id \in s.seen
    /\ s' = s

OpenTalkPeer(id) ==
    /\ Kind(id) = "Talk" /\ s.slot = Slot(id, "Owned")
    /\ s' = [s EXCEPT !.peer = @ \cup {id}]

SealDictation ==
    /\ Kind(Dictate) = "Dictate" /\ s.slot = Slot(Dictate, "Owned")
    /\ s' = [s EXCEPT !.slot = Slot(Dictate, "Releasing"), !.result = "Sealed"]

RecordUncertain ==
    /\ s.slot.phase = "Releasing"
    /\ s' = [s EXCEPT !.uncertain = TRUE]

StopExactHandle(id, handle) ==
    IF s.slot = Slot(id, "Releasing") /\ handle = Handle(id) /\ id \in s.live
    THEN s' = StopHandle(s, id)
    ELSE UNCHANGED s

Ack(id, handle) ==
    /\ LET matches == s.slot = Slot(id, "Releasing") /\ handle = Handle(id)
           stopped == id \in s.stopped
       IN IF matches /\ stopped
          THEN s' = [s EXCEPT !.slot = Free, !.receipts = @ \cup {<<id, handle>>}]
          ELSE UNCHANGED s

DeliverFinal ==
    IF Result(s) = "FinalPending"
    THEN [s EXCEPT !.result = "Written", !.writes = @ + 1,
                   !.writtenWithTalk = s.slot = Slot(Talk, "Owned"),
                   !.writtenAfterTalkAck = Receipt(Talk) \in s.receipts,
                   !.writePhase = s.slot.phase]
    ELSE s

IncumbentUnchanged ==
    /\ s'.slot = s.slot /\ s'.live = s.live /\ s'.retired = s.retired /\ s'.result = s.result

StaleGrantDisposesOnlyItsOwn(id) ==
    s.slot # Slot(id, "Reserved") =>
        /\ s'.slot = s.slot /\ s'.live = s.live /\ s'.stopped = s.stopped \cup {id}

AckUsesPriorStopEvidence(id, handle) ==
    /\ s'.live = s.live /\ s'.stopped = s.stopped
    /\ IF s.slot.phase = "Releasing" /\ s.slot.id = id /\ handle = Handle(id) /\ id \in s.stopped
       THEN s'.receipts = s.receipts \cup {<<id, handle>>}
       ELSE s'.slot = s.slot /\ s'.receipts = s.receipts

CaptureFacts(state) == <<state.live, state.stopped, state.replayStopped>>
FinalAuthority(state) ==
    <<state.result, state.writes, state.writtenWithTalk, state.writtenAfterTalkAck,
      state.writePhase, state.retiredAfterAck>>

FinalDeliveryUsesAuthority ==
    IF s.result = "Sealed" /\ Receipt(Dictate) \in s.receipts /\ Dictate \notin s.retired
    THEN s'.result = "Written" /\ s'.writes = s.writes + 1
    ELSE FinalAuthority(s') = FinalAuthority(s)

DenialAffectsOnlyRequest(id) ==
    /\ CaptureFacts(s') = CaptureFacts(s)
    /\ s'.slot = IF s.slot = Slot(id, "Reserved") THEN Free ELSE s.slot

StopAffectsOnlyCapture(id, handle) ==
    /\ s'.slot = s.slot
    /\ IF s.slot = Slot(id, "Releasing") /\ handle = Handle(id) /\ id \in s.live
       THEN s'.live = s.live \ {id} /\ s'.stopped = s.stopped \cup {id}
       ELSE CaptureFacts(s') = CaptureFacts(s)

ConfirmsExactStop(event, id, handle) ==
    /\ event = "Stop" /\ s.slot = Slot(id, "Releasing")
    /\ handle = Handle(id) /\ id \in s.live
    /\ id \in s'.stopped /\ id \notin s'.live

Observed(action, event, id, handle) ==
    /\ action
    /\ confirmedStops' = confirmedStops \cup
         (IF ConfirmsExactStop(event, id, handle) THEN {<<id, handle>>} ELSE {})
    /\ LET finalOwner == event \in {"Seal", "Final"} \/
                          (event = "Retire" /\ Kind(id) = "Dictate")
           permitted == [Admission |-> event = "Reserve" \/ s'.admitted = s.admitted,
                         Receipt |-> event = "Ack" \/ s'.receipts = s.receipts,
                         Final |-> finalOwner \/ FinalAuthority(s') = FinalAuthority(s),
                         Write |-> event # "Final" \/ FinalDeliveryUsesAuthority,
                         Retirement |-> s'.retired = s.retired \cup
                                            (IF event = "Retire" THEN {id} ELSE {}),
                         Busy |-> event # "Busy" \/ IncumbentUnchanged,
                         Grant |-> (event # "Grant" \/ StaleGrantDisposesOnlyItsOwn(id)) /\
                                   (event # "Replay" \/ s' = s),
                         Capture |-> event \in {"Grant", "Stop"} \/ CaptureFacts(s') = CaptureFacts(s),
                         Deny |-> event # "Deny" \/ DenialAffectsOnlyRequest(id),
                         Stop |-> event # "Stop" \/ StopAffectsOnlyCapture(id, handle),
                         Ack |-> event # "Ack" \/ AckUsesPriorStopEvidence(id, handle)]
       IN violations' = violations \cup {field \in DOMAIN permitted : ~permitted[field]}

Next ==
    \/ Observed(SealDictation, "Seal", Dictate, 0)
    \/ Observed(RecordUncertain, "Uncertain", 0, 0)
    \/ /\ Kind(Dictate) = "Dictate" /\ Dictate \in s.adopted
       /\ Observed(s' = DeliverFinal, "Final", Dictate, 0)
    \/ \E id \in Requests:
        \/ Observed(Reserve(id), "Reserve", id, 0)
        \/ Observed(RefuseBusy(id), "Busy", id, 0)
        \/ Observed(Grant(id), "Grant", id, Handle(id))
        \/ Observed(ReplayGrant(id), "Replay", id, Handle(id))
        \/ Observed(Retire(id), "Retire", id, 0)
        \/ Observed(Deny(id), "Deny", id, 0)
        \/ Observed(OpenTalkPeer(id), "Peer", id, 0)
        \/ \E handle \in Handles:
            \/ Observed(StopExactHandle(id, handle), "Stop", id, handle)
            \/ Observed(Ack(id, handle), "Ack", id, handle)

Acknowledged == {receipt[1] : receipt \in s.receipts}
Owed == s.adopted \ Acknowledged

BusyHasNoWork ==
    /\ s.permission \subseteq s.admitted
    /\ s.peer \subseteq s.adopted

NoQueue == s.queued = {}
OnlyExplicitAdmission == "Admission" \notin violations
OnlyAckIssuesReceipt == "Receipt" \notin violations
OnlyDictateControlsFinal == "Final" \notin violations
FinalDeliveryMatchesAuthority == "Write" \notin violations
OnlyExactRetire == "Retirement" \notin violations
BusyPreservesIncumbent == "Busy" \notin violations
GrantCallbackIsolation == "Grant" \notin violations
CaptureFactsHaveSource == "Capture" \notin violations
DenialCallbackIsolation == "Deny" \notin violations
StopCallbackIsolation == "Stop" \notin violations
AckCallbackIsolation == "Ack" \notin violations

ReservationStaysOwned ==
    s.pending \ s.retired = IF s.slot.phase = "Reserved" THEN {s.slot.id} ELSE {}

GrantKeepsExactResource ==
    /\ s.seen = s.live \cup s.stopped
    /\ s.live \intersect s.stopped = {}
    /\ s.seen \ s.adopted \subseteq s.stopped
    /\ s.stopped \intersect s.adopted \subseteq s.retired \cup
        (IF Kind(Dictate) = "Dictate" /\ s.result # "None" THEN {Dictate} ELSE {})
    /\ ~s.replayStopped

ReleaseStaysOwed ==
    Owed = IF s.slot.phase \in {"Owned", "Releasing"} THEN {s.slot.id} ELSE {}

OnlyStoppedCanBeAcknowledged ==
    s.receipts \subseteq {Receipt(id) : id \in s.adopted \intersect s.stopped}

ReceiptRequiresConfirmedStop == s.receipts \subseteq confirmedStops

NoFinalBeforeRelease ==
    (Result(s) \in {"FinalPending", "Written"} \/ s.writes > 0) => Dictate \in Acknowledged

NoWriteAfterRetirement ==
    /\ s.writes <= 1
    /\ Kind(Dictate) = "Dictate" /\ Dictate \in s.retired => s.writes = 0 /\ s.result = "Retired"

=============================================================================
