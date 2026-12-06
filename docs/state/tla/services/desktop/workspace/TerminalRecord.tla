---------------------------- MODULE TerminalRecord ----------------------------
\* One lane, one intent. Safety only.
\* The intent, including the initiator, is written before the helper effect.
\* Completion does not change that initiator.
\* An exit observed while inventory is the current input stays queued.
\* A title intent is the committed title, audited as the person, before the helper.
\* The negative controls drop the exit, audit a close as the helper, or owe a
\* title without that person's audit.
EXTENDS Naturals

VARIABLES step, bound, life, pending, audit, noted, title
vars == <<step, bound, life, pending, audit, noted, title>>

Init ==
  /\ step = 0
  /\ bound = FALSE
  /\ life = "absent"
  /\ pending = "none"
  /\ audit = "none"
  /\ noted = "none"
  /\ title = "same"

BeginInventory ==
  /\ step = 0
  /\ step' = 1
  /\ UNCHANGED <<bound, life, pending, audit, noted, title>>

\* Queued, not applied. The row is not bound yet.
NoteExit ==
  /\ step = 1
  /\ noted = "none"
  /\ noted' = "queued"
  /\ UNCHANGED <<step, bound, life, pending, audit, title>>

FinishInventory ==
  /\ step = 1
  /\ step' = 2
  /\ bound' = TRUE
  /\ life' = "running"
  /\ UNCHANGED <<pending, audit, noted, title>>

ApplyExit ==
  /\ step = 2
  /\ noted = "queued"
  /\ bound
  /\ noted' = "applied"
  /\ life' = "ended"
  /\ audit' = IF title = "owed" THEN audit ELSE IF pending = "person" THEN "person" ELSE "helper"
  /\ pending' = "none"
  /\ UNCHANGED <<step, bound, title>>

\* The intent and the audit are the same write, before the shell is killed.
WriteIntent ==
  /\ step = 2
  /\ life = "running"
  /\ pending = "none"
  /\ pending' = "person"
  /\ audit' = "person"
  /\ UNCHANGED <<step, bound, life, noted, title>>

\* Completion. The initiator already on the audit is not rewritten.
SettleClose ==
  /\ pending = "person"
  /\ life' = "absent"
  /\ pending' = "none"
  /\ UNCHANGED <<step, bound, noted, audit, title>>

\* The committed title and the person's audit, before the helper is told.
WriteTitle ==
  /\ step = 2
  /\ life = "running"
  /\ title = "same"
  /\ title' = "owed"
  /\ audit' = "person"
  /\ UNCHANGED <<step, bound, life, pending, noted>>

\* The helper now holds the committed title. The audit is not rewritten.
SettleTitle ==
  /\ title = "owed"
  /\ title' = "same"
  /\ UNCHANGED <<step, bound, life, pending, audit, noted>>

Next ==
  \/ BeginInventory
  \/ NoteExit
  \/ FinishInventory
  \/ ApplyExit
  \/ WriteIntent
  \/ SettleClose
  \/ WriteTitle
  \/ SettleTitle

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ step \in 0..2
  /\ bound \in BOOLEAN
  /\ life \in {"absent", "running", "ended"}
  /\ pending \in {"none", "person"}
  /\ audit \in {"none", "person", "helper"}
  /\ noted \in {"none", "queued", "applied"}
  /\ title \in {"same", "owed"}

\* An applied exit has a bound row that is ended. Dropping the exit first
\* leaves `noted = "applied"` while the row is still absent or running.
NoDroppedExit ==
  noted = "applied" => bound /\ life = "ended"

\* A close that removed the row was audited as that person, and the audit
\* was written with the intent rather than substituted at completion.
PersonSettled ==
  (life = "absent" /\ audit /= "none") => audit = "person"

\* A title the helper still owes was audited as the person in the commit
\* that recorded it. An unknown helper answer does not clear that.
TitleIntent ==
  title = "owed" => audit = "person"

=============================================================================
