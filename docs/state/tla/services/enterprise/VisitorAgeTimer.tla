---- MODULE VisitorAgeTimer ----------------------------------------------------
\* Enterprise layer, ENT-4 PR 1: two facts of a visitor session end by time
\* alone, with no writer to wake the sweep: B's held view passes its maximum
\* age, and the session's statement passes its expiry. One timer wakes the
\* sweep at the earlier of the two deadlines, and it may fire early (clock
\* rounding, skew). Each sweep reads which deadlines have passed and re-arms
\* the timer for any it read as not yet passed. A newer view moves the age
\* deadline and arms the timer too. Which deadline the timer aims at only
\* changes how soon the end is recorded: every call's gate reads both facts.
EXTENDS Integers, TLC

\* Design choices; a negative control is one edit.
RearmAfterSweep == TRUE  \* FALSE: the timer is armed only when a view is applied
RearmFromRead == TRUE    \* FALSE: the sweep re-arms from the clock when it ends

VARIABLES
  aged,     \* B's held view is past its maximum age   owner: time
  expired,  \* the session's statement is past its expiry owner: time
  views,    \* newer views B may still apply
  timer,    \* the timer is armed                       owner: the visitor roster
  wake,     \* the sweep is woken
  phase,    \* "idle" or "read": the sweep between its read and its end
  sawOpen,  \* the sweep read a deadline it covers as not yet passed
  session   \* "live" or "ended"                         owner: the visitor roster

vars == <<aged, expired, views, timer, wake, phase, sawOpen, session>>

Ok == ~aged /\ ~expired
Covered == ~aged \/ ~expired

Init ==
  /\ aged = FALSE /\ expired = FALSE /\ views = 1 /\ timer = TRUE
  /\ wake = FALSE /\ phase = "idle" /\ sawOpen = FALSE /\ session = "live"

\* Time passes a deadline. Nobody writes and nobody wakes.
Age == ~aged /\ aged' = TRUE /\ UNCHANGED <<expired, views, timer, wake, phase, sawOpen, session>>
Expire == ~expired /\ expired' = TRUE /\ UNCHANGED <<aged, views, timer, wake, phase, sawOpen, session>>

\* A newer view arrives: its age deadline is ahead, and the timer is armed.
ApplyView ==
  /\ views > 0 /\ views' = views - 1
  /\ aged' = FALSE /\ timer' = TRUE /\ wake' = TRUE
  /\ UNCHANGED <<expired, phase, sawOpen, session>>

\* The armed timer fires, maybe before any deadline has passed.
Fire ==
  /\ timer /\ timer' = FALSE /\ wake' = TRUE
  /\ UNCHANGED <<aged, expired, views, phase, sawOpen, session>>

SweepRead ==
  /\ wake /\ phase = "idle"
  /\ wake' = FALSE /\ phase' = "read"
  /\ sawOpen' = Covered
  /\ session' = IF session = "live" /\ ~Ok THEN "ended" ELSE session
  /\ UNCHANGED <<aged, expired, views, timer>>

SweepEnd ==
  /\ phase = "read" /\ phase' = "idle"
  /\ timer' = IF ~RearmAfterSweep THEN timer
              ELSE IF (IF RearmFromRead THEN sawOpen ELSE Covered) THEN TRUE
              ELSE timer
  /\ UNCHANGED <<aged, expired, views, wake, sawOpen, session>>

Next == Age \/ Expire \/ ApplyView \/ Fire \/ SweepRead \/ SweepEnd

Spec == Init /\ [][Next]_vars /\ WF_vars(Fire) /\ WF_vars(SweepRead) /\ WF_vars(SweepEnd)

TypeOK == session \in {"live", "ended"} /\ views \in 0..1

\* Once the timer is idle and the sweep quiet, a live session is in time.
NoSessionPastDeadline ==
  (~timer /\ ~wake /\ phase = "idle") => (session = "live" => Ok)

\* A session past a deadline is ended, unless a newer view puts it back in
\* time first. This is what the timer is for: the quiet-state invariant above
\* says nothing while the timer is armed.
EndsInTime == (session = "live" /\ ~Ok) ~> (session = "ended" \/ Ok)

\* Reachability witnesses: each is broken on purpose by a probe.
NoEarlyFire == ~(phase = "read" /\ Ok /\ session = "live" /\ ~timer)
NoAgedEnd == ~(session = "ended" /\ aged /\ ~expired)
NoExpiredEnd == ~(session = "ended" /\ expired /\ ~aged)

Witness == TRUE
==============================================================================
