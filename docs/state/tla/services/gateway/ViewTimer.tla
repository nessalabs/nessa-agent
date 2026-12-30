------------------------------ MODULE ViewTimer ------------------------------
EXTENDS Naturals, FiniteSets

CONSTANTS Length, MaxTime, MaxRevision, UndoWindow

VARIABLES
  now,
  state,
  revision,
  endsAt,
  remaining,
  closedAt,
  stopped,
  messaged,
  undoneLate,
  alarm,
  rings,
  press,
  appliedLate,
  chat,
  gateway

vars == <<now, state, revision, endsAt, remaining, closedAt, stopped, messaged, undoneLate, alarm,
          rings, press, appliedLate, chat, gateway>>

None == "none"
NoPress == [control |-> None, revision |-> 0]
Controls == {"pause", "resume", "cancel", "undo", "done", "again"}

Init ==
  /\ now = 0
  /\ state = "running"
  /\ revision = 1
  /\ endsAt = Length
  /\ remaining = 0
  /\ closedAt = 0
  /\ stopped = 0
  /\ messaged = FALSE
  /\ undoneLate = FALSE
  /\ alarm = 1
  /\ rings = {}
  /\ press = NoPress
  /\ appliedLate = FALSE
  /\ chat = "live"
  /\ gateway = "up"

Tick ==
  /\ now < MaxTime
  /\ now' = now + 1
  /\ stopped' = IF state \in {"paused", "cancelled"} THEN stopped + 1 ELSE stopped
  /\ UNCHANGED <<state, revision, endsAt, remaining, closedAt, messaged, undoneLate, alarm, rings, press, appliedLate, chat, gateway>>

PersonPresses(control) ==
  /\ gateway = "up"
  /\ chat = "live"
  /\ press = NoPress
  /\ press' = [control |-> control, revision |-> revision]
  /\ UNCHANGED <<now, state, revision, endsAt, remaining, closedAt, stopped, messaged, undoneLate, alarm,
                 rings, appliedLate, chat, gateway>>

Allowed(control) ==
  CASE control = "pause" -> state = "running" /\ now < endsAt
    [] control = "resume" -> state = "paused"
    [] control = "cancel" -> state = "paused" \/ (state = "running" /\ now < endsAt)
    [] control = "undo" -> state = "cancelled" /\ ~messaged /\ now - closedAt <= UndoWindow
    [] control = "done" -> state = "finished" /\ ~messaged
    [] control = "again" -> state = "finished"

Applies ==
  /\ press.revision = revision
  /\ chat = "live"
  /\ Allowed(press.control)

Apply ==
  /\ gateway = "up"
  /\ press # NoPress
  /\ Applies
  /\ revision < MaxRevision
  /\ revision' = revision + 1
  /\ appliedLate' = (appliedLate \/ press.revision # revision)
  /\ press' = NoPress
  /\ CASE press.control = "pause" ->
            /\ state' = "paused"
            /\ remaining' = endsAt - now
            /\ endsAt' = 0
            /\ alarm' = 0
            /\ UNCHANGED <<closedAt, messaged, undoneLate>>
       [] press.control = "resume" ->
            /\ state' = "running"
            /\ endsAt' = now + remaining
            /\ remaining' = 0
            /\ alarm' = revision + 1
            /\ UNCHANGED <<closedAt, messaged, undoneLate>>
       [] press.control = "cancel" ->
            /\ state' = "cancelled"
            /\ remaining' = IF state = "running" THEN endsAt - now ELSE remaining
            /\ endsAt' = 0
            /\ closedAt' = now
            /\ messaged' = FALSE
            /\ UNCHANGED undoneLate
            /\ alarm' = 0
       [] press.control = "undo" ->
            /\ state' = "running"
            /\ endsAt' = now + remaining
            /\ remaining' = 0
            /\ closedAt' = 0
            /\ undoneLate' = (undoneLate \/ messaged \/ now - closedAt > UndoWindow)
            /\ messaged' = FALSE
            /\ alarm' = revision + 1
       [] press.control = "done" ->
            /\ messaged' = TRUE
            /\ UNCHANGED <<state, endsAt, remaining, closedAt, undoneLate, alarm>>
       [] press.control = "again" ->
            /\ state' = "running"
            /\ endsAt' = now + Length
            /\ messaged' = FALSE
            /\ alarm' = revision + 1
            /\ UNCHANGED <<remaining, closedAt, undoneLate>>
  /\ stopped' = IF press.control = "again" THEN now ELSE stopped
  /\ rings' = IF press.control = "again" THEN {} ELSE rings
  /\ UNCHANGED <<now, chat, gateway>>

Refuse ==
  /\ gateway = "up"
  /\ press # NoPress
  /\ ~Applies
  /\ press' = NoPress
  /\ UNCHANGED <<now, state, revision, endsAt, remaining, closedAt, stopped, messaged, undoneLate, alarm,
                 rings, appliedLate, chat, gateway>>

AlarmFires ==
  /\ gateway = "up"
  /\ alarm # 0
  /\ alarm = revision
  /\ state = "running"
  /\ now >= endsAt
  /\ state' = "finished"
  /\ revision' = revision + 1
  /\ endsAt' = 0
  /\ alarm' = 0
  /\ messaged' = FALSE
  /\ rings' = rings \cup {[revision |-> revision, due |-> endsAt, at |-> now]}
  /\ UNCHANGED <<now, remaining, closedAt, stopped, undoneLate, press, appliedLate, chat, gateway>>

NextMessage ==
  /\ gateway = "up"
  /\ state \in {"cancelled", "finished"}
  /\ ~messaged
  /\ messaged' = TRUE
  /\ revision < MaxRevision
  /\ revision' = revision + 1
  /\ UNCHANGED <<now, state, endsAt, remaining, closedAt, stopped, undoneLate, alarm, rings, press, appliedLate, chat, gateway>>

DeleteChat ==
  /\ gateway = "up"
  /\ chat = "live"
  /\ chat' = "deleted"
  /\ state' = "gone"
  /\ alarm' = 0
  /\ endsAt' = 0
  /\ remaining' = 0
  /\ closedAt' = 0
  /\ stopped' = 0
  /\ messaged' = FALSE
  /\ press' = NoPress
  /\ UNCHANGED <<now, revision, undoneLate, rings, appliedLate, gateway>>

GatewayStops ==
  /\ gateway = "up"
  /\ gateway' = "down"
  /\ alarm' = 0
  /\ press' = NoPress
  /\ UNCHANGED <<now, state, revision, endsAt, remaining, closedAt, stopped, messaged, undoneLate, rings,
                 appliedLate, chat>>

GatewayStarts ==
  /\ gateway = "down"
  /\ gateway' = "up"
  /\ alarm' = IF state = "running" THEN revision ELSE 0
  /\ UNCHANGED <<now, state, revision, endsAt, remaining, closedAt, stopped, messaged, undoneLate, rings,
                 press, appliedLate, chat>>

Next ==
  \/ Tick
  \/ AlarmFires
  \/ NextMessage
  \/ DeleteChat
  \/ GatewayStops
  \/ GatewayStarts
  \/ \E control \in Controls : PersonPresses(control)
  \/ Apply
  \/ Refuse

Spec ==
  /\ Init
  /\ [][Next]_vars
  /\ WF_vars(Tick)
  /\ WF_vars(GatewayStarts)
  /\ SF_vars(AlarmFires)

TypeOK ==
  /\ now \in 0..MaxTime
  /\ state \in {"running", "paused", "finished", "cancelled", "gone"}
  /\ revision \in 1..(MaxRevision + 1)
  /\ endsAt \in 0..(MaxTime + Length)
  /\ remaining \in 0..Length
  /\ closedAt \in 0..MaxTime
  /\ stopped \in 0..MaxTime
  /\ messaged \in BOOLEAN
  /\ undoneLate \in BOOLEAN
  /\ appliedLate \in BOOLEAN
  /\ alarm \in 0..revision
  /\ chat \in {"live", "deleted"}
  /\ gateway \in {"up", "down"}

NeverRingsEarly == \A ring \in rings : ring.at >= ring.due

RingsAtMostOnce == Cardinality(rings) <= 1

RingsOnlyWhenFinished == rings # {} => state \in {"finished", "gone"}

StoppedTimerKeepsItsTime ==
  state \in {"paused", "cancelled"} => remaining > 0 /\ alarm = 0

AlarmIsForTheRunningTimer ==
  /\ alarm # 0 => state = "running" /\ alarm = revision
  /\ state = "running" /\ gateway = "up" => alarm = revision

DeletedChatHasNoTimer == chat = "deleted" => state = "gone" /\ alarm = 0

AppliedToWhatWasSeen == ~appliedLate

UndoOnlyInItsWindow == ~undoneLate

RunsForItsWholeLength ==
  /\ state = "running" => endsAt = Length + stopped
  /\ state = "finished" => \A ring \in rings : ring.due = Length + stopped

RunningTimerEnds ==
  (state = "running" /\ endsAt <= MaxTime) ~> state # "running"

=============================================================================
