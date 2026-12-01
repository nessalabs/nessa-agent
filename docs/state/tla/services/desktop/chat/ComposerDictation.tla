------------------------ MODULE ComposerDictation ------------------------
EXTENDS Naturals, Sequences

VARIABLE s

Talk == 3
NoLease == [id |-> 0, phase |-> "Free"]
NoSelection == [version |-> 0, identity |-> 0, text |-> <<>>]
Target(view) == IF view = 1 THEN "B" ELSE "A"
Drafts == [A |-> <<"a">>, B |-> <<"b">>]

Init ==
    \E scope \in {"Route", "Draft", "Mic"}:
        s = [scope |-> scope, run |-> 0, phase |-> "Idle",
             view |-> 0, origin |-> 0, draftId |-> 0, boundDraft |-> 0,
             pending |-> {}, issued |-> {}, closingIds |-> {},
             lease |-> NoLease, talkAsked |-> FALSE, stray |-> 0,
             drafts |-> Drafts, reason |-> "None", submission |-> "None",
             fault |-> "None", owed |-> 0, revoked |-> {}, version |-> 1,
             selected |-> NoSelection, submitted |-> <<>>,
             granted |-> {}, acknowledged |-> {}]

Start ==
    /\ s.phase = "Idle" /\ s.lease = NoLease
    /\ s.run < IF s.scope = "Draft" THEN 1 ELSE 2
    /\ s' = [s EXCEPT !.run = @ + 1, !.origin = s.view, !.boundDraft = s.draftId,
              !.phase = "Asking", !.pending = @ \cup {s.run + 1}, !.reason = "None",
              !.revoked = {},
              !.lease = [id |-> s.run + 1, phase |-> "Reserved"],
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

Retire(state) ==
    [IF state.phase \in {"Asking", "Recording"} THEN Close(state) ELSE state
     EXCEPT !.phase = "Idle",
            !.revoked = IF state.phase = "Finalizing" /\ state.owed = state.run
                        THEN @ \cup {state.run} ELSE @]

Cancel ==
    /\ s.phase # "Idle"
    /\ s' = [Retire(s) EXCEPT !.reason = "Cancel"]

EndTalk ==
    /\ s.lease.id = Talk /\ s.lease.phase \in {"Reserved", "Owned"}
    /\ s' = Close(s)

Navigate ==
    /\ s.scope = "Route" /\ s.run > 0 /\ s.view < 2
    /\ s' = [Retire(s) EXCEPT !.view = @ + 1]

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
           useDraft == origin = "Composer" /\ selectedNow
           accept == origin = "Talk" \/ useDraft
           payload == IF origin = "Talk" THEN <<"talk">> ELSE s.selected.text
           write == IF useDraft THEN <<>> ELSE s.drafts.A
           after == IF useDraft THEN Retire(s) ELSE s
       IN IF accept
          THEN s' = [after EXCEPT !.drafts.A = write, !.submission = origin,
                       !.submitted = payload, !.version = IF useDraft THEN @ + 1 ELSE @,
                       !.draftId = IF useDraft THEN @ + 1 ELSE @,
                       !.fault = CASE origin = "Composer" /\ ~selectedNow -> "StaleSelection"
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
    /\ s.scope = "Draft" /\ s.phase \in {"Recording", "Finalizing"}
    /\ s.submission = "None"
    /\ s.drafts.A = Drafts.A
    /\ s' = [s EXCEPT !.drafts.A = text, !.version = @ + 1]

ExpectedDraft(key) == [s.drafts EXCEPT ![key] = Append(@, "speech")]

Final(id) ==
    /\ s.scope # "Mic"
    /\ id \in s.closingIds \/ (id = s.run /\ s.phase = "Recording")
    /\ LET current == id = s.run
           ready == s.phase = "Finalizing" /\ s.run \in s.issued
           live == current /\ ready
           key == Target(s.origin)
           write == [s.drafts EXCEPT ![key] = Append(@, "speech")]
       IN IF live
          THEN s' = [s EXCEPT !.phase = IF ready THEN "Idle" ELSE @,
                       !.reason = IF ready THEN "Committed" ELSE @,
                       !.drafts = write, !.submission = @,
                       !.version = IF s.scope = "Draft" THEN @ + 1 ELSE @,
                       !.fault = CASE ~current \/ ~ready \/ s.origin # s.view
                                        \/ s.boundDraft # s.draftId -> "WrongFinal"
                                    [] write # ExpectedDraft(Target(s.view)) -> "LostEdit"
                                    [] OTHER -> @]
          ELSE UNCHANGED s

Partial(id) ==
    /\ id \in s.closingIds \/ (id = s.run /\ s.phase = "Recording")
    /\ LET write == s.drafts
       IN s' = [s EXCEPT !.drafts = write,
                  !.fault = IF write # s.drafts THEN "SavedPartial" ELSE @]

Failure(id) ==
    /\ id \in s.closingIds \/ (id = s.run /\ s.phase # "Idle")
    /\ LET live == id = s.run /\ s.phase # "Idle"
           apply == live
       IN IF apply
          THEN s' = [Retire(s) EXCEPT !.reason = "Failed",
                       !.fault = IF ~live THEN "WrongRetirement" ELSE @]
          ELSE UNCHANGED s

Empty(id) ==
    /\ id \in s.issued
    /\ LET live == id = s.run /\ s.phase = "Finalizing"
           consume == live
       IN IF consume
          THEN s' = [Retire(s) EXCEPT !.fault = IF ~live THEN "WrongRetirement" ELSE @]
          ELSE UNCHANGED s

Next ==
    /\ s.fault = "None"
    /\ \/ Start \/ StartTalk \/ EndTalk \/ Stop \/ Cancel \/ Navigate \/ RefuseSend
       \/ ReplaceDraft \/ SelectDraft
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
