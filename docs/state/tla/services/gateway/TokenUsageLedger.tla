---- MODULE TokenUsageLedger ----
\* One conversation's turns and the owner's token-usage ledger.
\* The SDK saves a turn's settlement, with the counts the prompt result
\* carried, in one write: `saved`. The ledger row is written from that saved
\* settlement, once when the turn settles and again on any retry or catch-up;
\* the primary key makes every write after the first a no-op. The unfinished
\* mark is cleared only once every saved count has its row, so a gateway that
\* stops between the settlement and the row catches up on its next start.
EXTENDS Naturals, FiniteSets

Turns == {"t1", "t2"}
Owners == {"p1", "p2"}
NoOwner == "none"

VARIABLES saved, started, rows, rowOwner, settleOwner, owner, marked, up, watching

vars == <<saved, started, rows, rowOwner, settleOwner, owner, marked, up, watching>>

TypeOK ==
  /\ saved \in [Turns -> {"none", "usage", "nousage"}]
  /\ started \in [Turns -> BOOLEAN]
  /\ rows \in [Turns -> 0..2]
  /\ rowOwner \in [Turns -> Owners \cup {NoOwner}]
  /\ settleOwner \in [Turns -> Owners \cup {NoOwner}]
  /\ owner \in Owners
  /\ marked \in BOOLEAN
  /\ up \in BOOLEAN
  /\ watching \subseteq Turns

Init ==
  /\ saved = [t \in Turns |-> "none"]
  /\ started = [t \in Turns |-> FALSE]
  /\ rows = [t \in Turns |-> 0]
  /\ rowOwner = [t \in Turns |-> NoOwner]
  /\ settleOwner = [t \in Turns |-> NoOwner]
  /\ owner = "p1"
  /\ marked = FALSE
  /\ up = TRUE
  /\ watching = {}

Idle == \A t \in Turns : started[t] => saved[t] # "none"

Ledgered == \A t \in Turns : saved[t] = "usage" => rows[t] >= 1

\* INSERT ... SELECT owner FROM conversations ... ON CONFLICT DO NOTHING:
\* only a saved settlement with counts writes, the owner is read in the same
\* statement, and a row already there is left alone.
Record(t) ==
  IF saved[t] = "usage" /\ rows[t] = 0
  THEN /\ rows' = [rows EXCEPT ![t] = rows[t] + 1]
       /\ rowOwner' = [rowOwner EXCEPT ![t] = owner]
  ELSE UNCHANGED <<rows, rowOwner>>

\* The mark is written before the agent is given the turn.
Start(t) ==
  /\ up
  /\ ~started[t]
  /\ started' = [started EXCEPT ![t] = TRUE]
  /\ marked' = TRUE
  /\ UNCHANGED <<saved, rows, rowOwner, settleOwner, owner, up, watching>>

\* The SDK saves the settlement once, with or without counts.
Settle(t) ==
  /\ up
  /\ started[t]
  /\ saved[t] = "none"
  /\ \E u \in {"usage", "nousage"} : saved' = [saved EXCEPT ![t] = u]
  /\ settleOwner' = [settleOwner EXCEPT ![t] = owner]
  /\ watching' = watching \cup {t}
  /\ UNCHANGED <<started, rows, rowOwner, owner, marked, up>>

\* The turn's watcher writes its row when the receipt settles.
Watch(t) ==
  /\ up
  /\ t \in watching
  /\ Record(t)
  /\ watching' = watching \ {t}
  /\ UNCHANGED <<saved, started, settleOwner, owner, marked, up>>

\* A retried submission finds the receipt already settled and writes again.
Retry(t) ==
  /\ up
  /\ saved[t] # "none"
  /\ Record(t)
  /\ UNCHANGED <<saved, started, settleOwner, owner, marked, up, watching>>

\* Before the mark is cleared, every settled turn in the history is written.
CatchUp(t) ==
  /\ up
  /\ marked
  /\ saved[t] # "none"
  /\ Record(t)
  /\ UNCHANGED <<saved, started, settleOwner, owner, marked, up, watching>>

ClearMark ==
  /\ up
  /\ marked
  /\ Idle
  /\ Ledgered
  /\ marked' = FALSE
  /\ UNCHANGED <<saved, started, rows, rowOwner, settleOwner, owner, up, watching>>

\* Phase 4's owner.transfer: it moves a conversation only once every saved
\* count has its row, so no row is attributed to the new owner.
Transfer(o) ==
  /\ up
  /\ o # owner
  /\ Ledgered
  /\ owner' = o
  /\ UNCHANGED <<saved, started, rows, rowOwner, settleOwner, marked, up, watching>>

\* A stop loses every watcher; saved settlements, rows and the mark stay.
Crash ==
  /\ up
  /\ up' = FALSE
  /\ watching' = {}
  /\ UNCHANGED <<saved, started, rows, rowOwner, settleOwner, owner, marked>>

Restart ==
  /\ ~up
  /\ up' = TRUE
  /\ UNCHANGED <<saved, started, rows, rowOwner, settleOwner, owner, marked, watching>>

Next ==
  \/ \E t \in Turns : Start(t) \/ Settle(t) \/ Watch(t) \/ Retry(t) \/ CatchUp(t)
  \/ ClearMark
  \/ \E o \in Owners : Transfer(o)
  \/ Crash
  \/ Restart

Spec == Init /\ [][Next]_vars

\* A retried settle never counts a turn twice.
OneRowPerTurn == \A t \in Turns : rows[t] <= 1

\* A row comes only from counts the prompt result carried.
NoEstimate == \A t \in Turns : rows[t] >= 1 => saved[t] = "usage"

\* Once the mark is gone, every saved count has its row.
NoLostUsage == ~marked => Ledgered

\* A row names the owner the conversation had when the turn settled.
OwnerAsItWas == \A t \in Turns : rows[t] >= 1 => rowOwner[t] = settleOwner[t]
====
