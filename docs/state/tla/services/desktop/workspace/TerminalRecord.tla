---------------------------- MODULE TerminalRecord ----------------------------
\* One lane, one terminal record. Safety only.
\* An exit observed while inventory is the current input stays queued.
\* A person's unknown close stays the pending intent until a later input
\* settles it. The negative controls drop the exit, or audit that close
\* as the helper.
EXTENDS Naturals

VARIABLES step, bound, life, pending, audit, noted
vars == <<step, bound, life, pending, audit, noted>>

Init ==
  /\ step = 0
  /\ bound = FALSE
  /\ life = "absent"
  /\ pending = "none"
  /\ audit = "none"
  /\ noted = "none"

BeginInventory ==
  /\ step = 0
  /\ step' = 1
  /\ UNCHANGED <<bound, life, pending, audit, noted>>

\* Queued, not applied. The row is not bound yet.
NoteExit ==
  /\ step = 1
  /\ noted = "none"
  /\ noted' = "queued"
  /\ UNCHANGED <<step, bound, life, pending, audit>>

FinishInventory ==
  /\ step = 1
  /\ step' = 2
  /\ bound' = TRUE
  /\ life' = "running"
  /\ UNCHANGED <<pending, audit, noted>>

ApplyExit ==
  /\ step = 2
  /\ noted = "queued"
  /\ bound
  /\ noted' = "applied"
  /\ life' = "ended"
  /\ audit' = IF pending = "person" THEN "person" ELSE "helper"
  /\ pending' = "none"
  /\ UNCHANGED <<step, bound>>

UnknownClose ==
  /\ step = 2
  /\ life = "running"
  /\ pending = "none"
  /\ pending' = "person"
  /\ UNCHANGED <<step, bound, life, audit, noted>>

SettleClose ==
  /\ pending = "person"
  /\ life' = "absent"
  /\ audit' = "person"
  /\ pending' = "none"
  /\ UNCHANGED <<step, bound, noted>>

Next ==
  \/ BeginInventory
  \/ NoteExit
  \/ FinishInventory
  \/ ApplyExit
  \/ UnknownClose
  \/ SettleClose

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ step \in 0..2
  /\ bound \in BOOLEAN
  /\ life \in {"absent", "running", "ended"}
  /\ pending \in {"none", "person"}
  /\ audit \in {"none", "person", "helper"}
  /\ noted \in {"none", "queued", "applied"}

\* An applied exit has a bound row that is ended. Dropping the exit first
\* leaves `noted = "applied"` while the row is still absent or running.
NoDroppedExit ==
  noted = "applied" => bound /\ life = "ended"

\* A close that removed the row was audited as that person.
PersonSettled ==
  (life = "absent" /\ audit /= "none") => audit = "person"

=============================================================================
