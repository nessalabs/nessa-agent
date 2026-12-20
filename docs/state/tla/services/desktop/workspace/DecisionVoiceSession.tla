---- MODULE DecisionVoiceSession ----
\* One voice session across the Decisions queue (two asks: a1 easy-to-undo,
\* a2 hard-to-undo).
\* Owners:
\* - Gateway owns the call grant, the 30s call lease, Cedar decision.settle,
\*   and whether each ask still waits.
\* - Window's Decisions viewer reducer owns drafts, the one 4s Undo hold, and
\*   the send path (voice tools call into it).
\* - Window owns screen focus; every voice tool names its ask explicitly.
EXTENDS Naturals

CONSTANTS Asks, EasyAsk, HardAsk, LeaseTtl, AutoWait, MaxTime

VARIABLES
  call,          \* "off" | "live" | "ended"
  now,           \* 0..MaxTime
  leaseUntil,    \* 0 (no lease) or > 0 (lease expires at this time)
  pauseEndedAt,  \* 0 (never ended) or time when call pause ended/expired
  focus,         \* ask currently shown on screen
  askState,      \* [Asks -> {"waiting", "elsewhere", "voice", "auto_pick"}]
  draft,         \* [Asks -> {"none", "filled", "read_back"}]
  held,          \* "none" | a \in Asks (window's 4s Undo hold)
  answeredGone,  \* TRUE if voice settled an ask that was no longer waiting
  sentUnsaid,    \* TRUE if voice held/settled without prior read-back for that ask
  sentHard,      \* TRUE if voice settled a hard-to-undo ask
  wrongUndo,     \* TRUE if voice undo cancelled a different ask's hold
  autoWhileLease,\* TRUE if auto-pick fired while lease was live
  autoEarly      \* TRUE if auto-pick fired before max(0, pauseEndedAt) + AutoWait

vars == <<
  call, now, leaseUntil, pauseEndedAt, focus, askState, draft, held,
  answeredGone, sentUnsaid, sentHard, wrongUndo, autoWhileLease, autoEarly
>>

LeaseLive == leaseUntil > 0 /\ now < leaseUntil

DueTime == pauseEndedAt + AutoWait

Target(a) == a

CanVoiceSend(a) == a = EasyAsk

CanGatewaySettle(a) ==
  /\ askState[a] = "waiting"
  /\ call = "live"
  /\ a = EasyAsk

UndoMatches(a) == held = a

ResetCall ==
  /\ focus' = EasyAsk
  /\ draft' = [a \in Asks |-> "none"]

Init ==
  /\ call = "off"
  /\ now = 0
  /\ leaseUntil = 0
  /\ pauseEndedAt = 0
  /\ focus = EasyAsk
  /\ askState = [a \in Asks |-> "waiting"]
  /\ draft = [a \in Asks |-> "none"]
  /\ held = "none"
  /\ answeredGone = FALSE
  /\ sentUnsaid = FALSE
  /\ sentHard = FALSE
  /\ wrongUndo = FALSE
  /\ autoWhileLease = FALSE
  /\ autoEarly = FALSE

\* Start the single Decisions voice session; gateway mints grant + starts lease.
StartCall ==
  /\ call = "off"
  /\ now < MaxTime
  /\ call' = "live"
  /\ leaseUntil' = now + LeaseTtl
  /\ UNCHANGED <<
       now, pauseEndedAt, focus, askState, draft, held,
       answeredGone, sentUnsaid, sentHard, wrongUndo, autoWhileLease, autoEarly
     >>

\* Window ends the call cleanly: lease ends now, callPauseEndedAtMs stamped.
EndCall ==
  /\ call = "live"
  /\ call' = "ended"
  /\ leaseUntil' = 0
  /\ pauseEndedAt' = IF now > pauseEndedAt THEN now ELSE pauseEndedAt
  /\ ResetCall
  /\ UNCHANGED <<
       now, askState, held,
       answeredGone, sentUnsaid, sentHard, wrongUndo, autoWhileLease, autoEarly
     >>

\* Lease expires without renewal once now reaches leaseUntil.
LeaseExpire ==
  /\ leaseUntil > 0
  /\ now >= leaseUntil
  /\ leaseUntil' = 0
  /\ pauseEndedAt' = IF leaseUntil > pauseEndedAt THEN leaseUntil ELSE pauseEndedAt
  /\ call' = IF call = "live" THEN "ended" ELSE call
  /\ ResetCall
  /\ UNCHANGED <<
       now, askState, held,
       answeredGone, sentUnsaid, sentHard, wrongUndo, autoWhileLease, autoEarly
     >>

\* Screen focus moves independently of the voice's mental model.
MoveFocus(a) ==
  /\ call = "live"
  /\ held = "none"
  /\ focus # a
  /\ focus' = a
  /\ UNCHANGED <<
       call, now, leaseUntil, pauseEndedAt, askState, draft, held,
       answeredGone, sentUnsaid, sentHard, wrongUndo, autoWhileLease, autoEarly
     >>

\* An ask is answered elsewhere (chat, phone, another window).
AnsweredElsewhere ==
  /\ askState[EasyAsk] = "waiting"
  /\ askState' = [askState EXCEPT ![EasyAsk] = "elsewhere"]
  /\ UNCHANGED <<
       call, now, leaseUntil, pauseEndedAt, focus, draft, held,
       answeredGone, sentUnsaid, sentHard, wrongUndo, autoWhileLease, autoEarly
     >>

\* Voice fills a draft for named ask a.
VoiceFill(a) ==
  /\ call = "live"
  /\ askState[a] = "waiting"
  /\ draft[a] = "none"
  /\ draft' = [draft EXCEPT ![a] = "filled"]
  /\ UNCHANGED <<
       call, now, leaseUntil, pauseEndedAt, focus, askState, held,
       answeredGone, sentUnsaid, sentHard, wrongUndo, autoWhileLease, autoEarly
     >>

\* Voice reads back the filled choice for named ask a.
VoiceReadBack(a) ==
  /\ call = "live"
  /\ draft[a] = "filled"
  /\ draft' = [draft EXCEPT ![a] = "read_back"]
  /\ UNCHANGED <<
       call, now, leaseUntil, pauseEndedAt, focus, askState, held,
       answeredGone, sentUnsaid, sentHard, wrongUndo, autoWhileLease, autoEarly
     >>

\* Voice calls decide(a): must have read back Target(a), easy-only, into window hold.
VoiceDecide(a) ==
  LET t == Target(a) IN
  /\ call = "live"
  /\ held = "none"
  /\ draft[a] = "read_back"
  /\ CanVoiceSend(t)
  /\ held' = t
  /\ sentUnsaid' = (sentUnsaid \/ draft[t] # "read_back")
  /\ sentHard' = (sentHard \/ t # EasyAsk)
  /\ UNCHANGED <<
       call, now, leaseUntil, pauseEndedAt, focus, askState, draft,
       answeredGone, wrongUndo, autoWhileLease, autoEarly
     >>

\* Voice calls undo(a) while a hold is active.
VoiceUndo(a) ==
  /\ call = "live"
  /\ held # "none"
  /\ UndoMatches(a)
  /\ wrongUndo' = (wrongUndo \/ held # a)
  /\ held' = "none"
  /\ UNCHANGED <<
       call, now, leaseUntil, pauseEndedAt, focus, askState, draft,
       answeredGone, sentUnsaid, sentHard, autoWhileLease, autoEarly
     >>

\* Hold finishes and window sends to gateway decision.settle (actor voice).
HoldReleases ==
  LET a == held IN
  /\ a # "none"
  /\ held' = "none"
  /\ IF CanGatewaySettle(a)
       THEN /\ answeredGone' = (answeredGone \/ askState[a] # "waiting")
            /\ sentHard' = (sentHard \/ a # EasyAsk)
            /\ askState' = [askState EXCEPT ![a] = "voice"]
       ELSE UNCHANGED <<answeredGone, sentHard, askState>>
  /\ UNCHANGED <<
       call, now, leaseUntil, pauseEndedAt, focus, draft,
       sentUnsaid, wrongUndo, autoWhileLease, autoEarly
     >>

\* Auto-pick fires for EasyAsk when not paused by a live lease and due time passed.
AutoPickFires ==
  /\ askState[EasyAsk] = "waiting"
  /\ ~LeaseLive
  /\ leaseUntil = 0
  /\ now >= DueTime
  /\ autoWhileLease' = (autoWhileLease \/ LeaseLive)
  /\ autoEarly' = (autoEarly \/ now < DueTime)
  /\ askState' = [askState EXCEPT ![EasyAsk] = "auto_pick"]
  /\ UNCHANGED <<
       call, now, leaseUntil, pauseEndedAt, focus, draft, held,
       answeredGone, sentUnsaid, sentHard, wrongUndo
     >>

\* Monotonic gateway clock ticks forward; a lease due at now expires before time moves past it.
Tick ==
  /\ now < MaxTime
  /\ (leaseUntil = 0 \/ now < leaseUntil)
  /\ now' = now + 1
  /\ UNCHANGED <<
       call, leaseUntil, pauseEndedAt, focus, askState, draft, held,
       answeredGone, sentUnsaid, sentHard, wrongUndo, autoWhileLease, autoEarly
     >>

Next ==
  \/ StartCall
  \/ EndCall
  \/ LeaseExpire
  \/ \E a \in Asks : MoveFocus(a)
  \/ AnsweredElsewhere
  \/ \E a \in Asks : VoiceFill(a)
  \/ \E a \in Asks : VoiceReadBack(a)
  \/ \E a \in Asks : VoiceDecide(a)
  \/ \E a \in Asks : VoiceUndo(a)
  \/ HoldReleases
  \/ AutoPickFires
  \/ Tick

Spec == Init /\ [][Next]_vars /\ WF_vars(Tick) /\ WF_vars(LeaseExpire)

TypeOK ==
  /\ call \in {"off", "live", "ended"}
  /\ now \in 0..MaxTime
  /\ leaseUntil \in 0..(MaxTime + LeaseTtl)
  /\ pauseEndedAt \in 0..MaxTime
  /\ focus \in Asks
  /\ askState \in [Asks -> {"waiting", "elsewhere", "voice", "auto_pick"}]
  /\ draft \in [Asks -> {"none", "filled", "read_back"}]
  /\ held \in Asks \cup {"none"}

NeverAnswersAGoneAsk == ~answeredGone
SendsOnlyWhatWasSaid == ~sentUnsaid
VoiceNeverSendsIrreversible == ~sentHard /\ askState[HardAsk] # "voice"
UndoActsOnTheNamedAsk == ~wrongUndo
NoAutoPickWhileLeaseLive == ~autoWhileLease
WaitRestartsFromPauseEnd == ~autoEarly
LeaseExpires == leaseUntil = 0 \/ now <= leaseUntil
====
