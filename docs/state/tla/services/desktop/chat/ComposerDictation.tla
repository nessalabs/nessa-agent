------------------------ MODULE ComposerDictation ------------------------
EXTENDS Naturals, Sequences

VARIABLE s

Talk == 3
NoLease == [id |-> 0, phase |-> "Free"]
NoSelection == [version |-> 0, identity |-> 0, text |-> <<>>]
Target(view) == IF view = 1 THEN "B" ELSE "A"
Drafts == [A |-> <<"a", "z">>, B |-> <<"b">>]
NoKept == [draft |-> 9, version |-> 0]

Init ==
    \E scope \in {"Route", "Draft", "Mic", "Box"}:
        s = [scope |-> scope, run |-> 0, phase |-> "Idle",
             view |-> 0, origin |-> 0, draftId |-> 0, boundDraft |-> 0,
             pending |-> {}, issued |-> {}, closingIds |-> {},
             lease |-> NoLease, talkAsked |-> FALSE, stray |-> 0,
             drafts |-> Drafts, reason |-> "None", submission |-> "None",
             fault |-> "None", owed |-> 0, revoked |-> {}, version |-> 1,
             selected |-> NoSelection, submitted |-> <<>>,
             granted |-> {}, acknowledged |-> {},
             mark |-> 0, heard |-> FALSE, kept |-> NoKept,
             box |-> "Open"]

Start ==
    /\ s.phase = "Idle" /\ s.lease = NoLease /\ s.box = "Open"
    /\ s.run < IF s.scope \in {"Draft", "Box"} THEN 1 ELSE 2
    /\ LET id == s.run + 1
       IN s' = [s EXCEPT !.run = id, !.phase = "Asking", !.origin = s.view,
                  !.boundDraft = s.draftId, !.pending = @ \cup {id},
                  !.lease = [id |-> id, phase |-> "Reserved"], !.reason = "None",
                  !.revoked = {}, !.mark = s.version, !.heard = FALSE, !.kept = NoKept,
                  !.fault = IF s.lease # NoLease THEN "LeaseStolen" ELSE @]

StartTalk ==
    /\ s.scope = "Mic" /\ ~s.talkAsked /\ s.lease = NoLease
    /\ s' = [s EXCEPT !.talkAsked = TRUE, !.pending = @ \cup {Talk},
              !.lease = [id |-> Talk, phase |-> "Reserved"],
              !.fault = IF s.lease # NoLease THEN "LeaseStolen" ELSE @]

Grant(id) ==
    /\ id \in s.pending
    /\ LET live == s.lease = [id |-> id, phase |-> "Reserved"]
           dispose == ~live
       IN s' = [s EXCEPT !.pending = @ \ {id},
                  !.phase = IF live /\ id # Talk THEN "Recording" ELSE @,
                  !.lease = IF live THEN [id |-> id, phase |-> "Owned"] ELSE @,
                  !.owed = IF live THEN id ELSE @,
                  !.granted = IF live THEN @ \cup {id} ELSE @,
                  !.stray = IF ~live /\ ~dispose THEN id ELSE @]

Deny(id) ==
    /\ id \in s.pending
    /\ LET live == s.lease = [id |-> id, phase |-> "Reserved"]
           applyDenial == live
       IN s' = [s EXCEPT !.pending = @ \ {id},
                  !.lease = IF applyDenial THEN NoLease ELSE @,
                  !.phase = IF applyDenial /\ s.lease.id # Talk THEN "Idle" ELSE @,
                  !.fault = IF applyDenial /\ ~live THEN "WrongRetirement" ELSE @]

Close(state) ==
    CASE state.lease.phase = "Reserved" -> [state EXCEPT !.lease = NoLease]
      [] state.lease.phase = "Owned" ->
           [state EXCEPT !.lease.phase = "Releasing",
                         !.closingIds = @ \cup {state.lease.id}]
      [] OTHER -> state

Stop ==
    /\ s.phase = "Recording"
    /\ s' = [Close(s) EXCEPT !.phase = "Finalizing"]

Released(id) ==
    /\ id \in s.closingIds
    /\ LET matches == s.lease = [id |-> id, phase |-> "Releasing"]
           apply == matches
       IN IF apply
          THEN s' = [s EXCEPT !.lease = NoLease,
                       !.owed = IF s.owed = id THEN 0 ELSE @,
                       !.acknowledged = IF matches THEN @ \cup {id} ELSE @,
                       !.issued = IF s.phase = "Finalizing" /\ id = s.run THEN @ \cup {id} ELSE @,
                       !.fault = IF ~matches THEN "WrongRelease" ELSE @]
          ELSE UNCHANGED s

Ended(reason) == IF s.scope = "Draft" THEN reason ELSE "None"

Retire(state) ==
    [IF state.phase \in {"Asking", "Recording"} THEN Close(state) ELSE state
     EXCEPT !.phase = "Idle", !.heard = FALSE,
            !.revoked = IF state.phase = "Finalizing" /\ state.owed = state.run
                        THEN @ \cup {state.run} ELSE @]

Cancel ==
    /\ s.phase # "Idle"
    /\ s' = [Retire(s) EXCEPT !.reason = Ended("Cancel"),
              !.kept = IF s.heard /\ s.scope = "Draft" THEN [draft |-> s.draftId, version |-> s.version] ELSE NoKept]

Words(draft, mark, version) ==
    IF mark = version /\ Len(draft) = 2
    THEN <<draft[1], "speech", draft[2]>>
    ELSE Append(draft, "speech")

Undo ==
    /\ s.kept # NoKept /\ s.phase = "Idle"
    /\ LET same == s.kept.version = s.version /\ s.kept.draft = s.draftId
           allowed == same
       IN IF allowed
          THEN s' = [s EXCEPT !.kept = NoKept, !.version = @ + 1, !.reason = "Restored",
                       !.drafts.A = Words(@, s.mark, s.version),
                       !.fault = IF ~same THEN "WrongUndo" ELSE @]
          ELSE UNCHANGED s

EndTalk ==
    /\ s.lease.id = Talk /\ s.lease.phase \in {"Reserved", "Owned"}
    /\ s' = Close(s)

Navigate ==
    /\ s.scope = "Route" /\ s.run > 0 /\ s.view < 2
    /\ LET speaking == s.phase \in {"Recording", "Finalizing"}
           after == IF speaking THEN s ELSE Retire(s)
       IN s' = [after EXCEPT !.view = @ + 1,
                  !.fault = IF speaking /\ after.phase = "Idle" THEN "LostWords" ELSE @]

CloseBox ==
    /\ s.scope = "Box" /\ s.box = "Open"
    /\ s' = [Retire(s) EXCEPT !.box = "Closed"]

ReplaceDraft ==
    /\ s.scope = "Draft" /\ s.draftId = 0 /\ s.submission = "None"
    /\ s.phase = "Finalizing"
    /\ s' = [Retire(s) EXCEPT !.draftId = 1, !.reason = "Replacement"]

SelectDraft ==
    /\ s.scope = "Draft" /\ s.selected = NoSelection
    /\ s.submission = "None" /\ s.drafts.A # <<>>
    /\ s.phase \in {"Recording", "Finalizing"} \/ s.reason = "Committed"
    /\ s' = [s EXCEPT !.selected = [version |-> s.version, identity |-> s.draftId,
                                    text |-> s.drafts.A]]

Send(origin) ==
    /\ s.scope = "Draft" /\ s.submission = "None"
    /\ IF origin = "Composer" THEN s.selected # NoSelection
       ELSE s.selected = NoSelection /\ (s.phase = "Finalizing" \/ s.reason = "Committed")
    /\ LET selectedNow == s.selected.version = s.version /\ s.selected.identity = s.draftId
                          /\ s.selected.text = s.drafts.A
           speaking == s.phase # "Idle"
           useDraft == origin = "Composer" /\ selectedNow /\ ~speaking
           accept == origin = "Talk" \/ useDraft
           payload == IF origin = "Talk" THEN <<"talk">> ELSE s.selected.text
           write == IF useDraft THEN <<>> ELSE s.drafts.A
           after == s
       IN IF accept
          THEN s' = [after EXCEPT !.drafts.A = write, !.submission = origin,
                       !.submitted = payload, !.version = IF useDraft THEN @ + 1 ELSE @,
                       !.draftId = IF useDraft THEN @ + 1 ELSE @,
                       !.fault = CASE origin = "Composer" /\ ~selectedNow -> "StaleSelection"
                                    [] origin = "Composer" /\ speaking -> "SentWhileSpeaking"
                                    [] origin = "Composer" /\ payload # s.selected.text -> "WrongSendPayload"
                                    [] origin = "Talk" /\ (write # s.drafts.A \/ after.phase # s.phase
                                          \/ payload # <<"talk">>) -> "TalkConsumesDraft"
                                    [] OTHER -> @]
          ELSE s' = [s EXCEPT !.submission = "Refused"]

RefuseSend ==
    /\ s.scope = "Draft" /\ s.phase = "Finalizing" /\ s.reason = "None"
    /\ s.selected = NoSelection /\ s.submission = "None" /\ s.run \in s.issued
    /\ LET after == s
       IN s' = [after EXCEPT !.reason = "RefusedSend",
                  !.fault = IF after.phase # s.phase THEN "WrongRetirement" ELSE @]

Edit(text) ==
    /\ s.scope = "Draft" /\ (s.phase \in {"Recording", "Finalizing"} \/ s.kept # NoKept)
    /\ s.submission = "None"
    /\ s.drafts.A = Drafts.A
    /\ s' = [s EXCEPT !.drafts.A = text, !.version = @ + 1]

Typed(text) == SelectSeq(text, LAMBDA piece: piece # "speech")

KeepsWhatWasTyped(after) ==
    \A key \in DOMAIN s.drafts:
        /\ Typed(after[key]) = Typed(s.drafts[key])
        /\ (key = Target(s.origin)) <=> (after[key] # s.drafts[key])

Final(id) ==
    /\ s.scope # "Mic"
    /\ id \in s.closingIds \/ (id = s.run /\ s.phase = "Recording")
    /\ LET current == id = s.run
           ready == s.phase = "Finalizing" /\ s.run \in s.issued
           live == current /\ ready
           key == Target(s.origin)
           write == [s.drafts EXCEPT ![key] = Words(@, s.mark, s.version)]
       IN IF live
          THEN s' = [s EXCEPT !.phase = IF ready THEN "Idle" ELSE @,
                       !.reason = IF ready THEN Ended("Committed") ELSE @,
                       !.drafts = write, !.submission = @, !.heard = FALSE,
                       !.version = IF s.scope = "Draft" THEN @ + 1 ELSE @,
                       !.fault = CASE s.box = "Closed" -> "WroteClosedBox"
                                    [] ~current \/ ~ready \/ s.boundDraft # s.draftId -> "WrongFinal"
                                    [] ~KeepsWhatWasTyped(write) -> "LostEdit"
                                    [] OTHER -> @]
          ELSE UNCHANGED s

Partial(id) ==
    /\ id \in s.closingIds \/ (id = s.run /\ s.phase = "Recording")
    /\ LET write == s.drafts
       IN s' = [s EXCEPT !.drafts = write,
                  !.heard = IF id = s.run /\ s.phase = "Recording" /\ s.scope # "Mic" THEN TRUE ELSE @,
                  !.fault = IF write # s.drafts THEN "SavedPartial" ELSE @]

Failure(id) ==
    /\ id \in s.closingIds \/ (id = s.run /\ s.phase # "Idle")
    /\ LET live == id = s.run /\ s.phase # "Idle"
           apply == live
           key == Target(s.origin)
           keep == s.heard
           write == IF keep THEN [s.drafts EXCEPT ![key] = Words(@, s.mark, s.version)] ELSE s.drafts
       IN IF apply
          THEN s' = [Retire(s) EXCEPT !.reason = Ended("Failed"), !.drafts = write,
                       !.version = IF keep /\ s.scope = "Draft" THEN @ + 1 ELSE @,
                       !.fault = CASE ~live -> "WrongRetirement"
                                    [] keep /\ s.box = "Closed" -> "WroteClosedBox"
                                    [] s.heard /\ write = s.drafts -> "LostWords"
                                    [] OTHER -> @]
          ELSE UNCHANGED s

Empty(id) ==
    /\ id \in s.issued /\ ~(id = s.run /\ s.heard)
    /\ LET live == id = s.run /\ s.phase = "Finalizing"
           consume == live
       IN IF consume
          THEN s' = [Retire(s) EXCEPT !.fault = IF ~live THEN "WrongRetirement" ELSE @]
          ELSE UNCHANGED s

Next ==
    /\ s.fault = "None"
    /\ \/ Start \/ Undo \/ StartTalk \/ EndTalk \/ Stop \/ Cancel \/ Navigate \/ RefuseSend
       \/ CloseBox \/ ReplaceDraft \/ SelectDraft
       \/ \E text \in {<<"edited">>, <<>>}: Edit(text)
       \/ \E origin \in {"Composer", "Talk"}: Send(origin)
       \/ \E id \in 1..Talk: Grant(id) \/ Deny(id) \/ Released(id)
       \/ \E id \in 1..2: Final(id) \/ Partial(id) \/ Failure(id) \/ Empty(id)

OnlyLiveStoppedFinal == s.fault # "WrongFinal"
OnlyFinalEditsDraft == s.fault # "SavedPartial"
PreserveLiveDraft == s.fault # "LostEdit"
NeverAutoSend == s.submission # "Dictation"
DisposeLateGrant == s.stray = 0
OnlyMatchingRelease == s.fault # "WrongRelease"
OnlyLiveRetires == s.fault # "WrongRetirement"
WordsSurvive == s.fault # "LostWords"
AskOnlyOnScreen == s.phase = "Asking" => s.view = s.origin
ClosedBoxIsLeftAlone == s.fault # "WroteClosedBox"
ClosedBoxNeverListens ==
    s.box = "Closed" => s.phase = "Idle" /\ (s.lease.phase = "Free" \/ s.lease.phase = "Releasing")
UndoOnlyUntouched == s.fault # "WrongUndo"
NoSendWhileSpeaking == s.fault # "SentWhileSpeaking"
OnlySelectedDraftIsConsumed == s.fault \notin {"StaleSelection", "TalkConsumesDraft", "WrongSendPayload"}
ReleaseRemainsOwed ==
    /\ s.granted \ s.acknowledged = (IF s.owed = 0 THEN {} ELSE {s.owed})
    /\ s.owed # 0 => s.lease.id = s.owed /\ s.lease.phase \in {"Owned", "Releasing"}
NoRevokedFinalization == s.issued \intersect s.revoked = {}
ExclusiveMic ==
    /\ s.fault # "LeaseStolen"
    /\ (s.phase = "Asking" => s.lease = [id |-> s.run, phase |-> "Reserved"])
    /\ (s.phase = "Recording" => s.lease = [id |-> s.run, phase |-> "Owned"])
ReleasedBeforeFinalization ==
    s.phase = "Finalizing" /\ s.run \in s.issued => s.lease.id # s.run

=============================================================================
