---- MODULE PublishHold ----
\* What publish_file keeps. Holds are keyed by the bytes: bytes already held
\* are shared, new bytes are held under the call's own claim. The record can
\* be refused (lease ended or replaced, no room, conversation deleted), the
\* conversation can be deleted or closed, and a call can be abandoned at any
\* point. A refused or abandoned call lets go only of what it claimed, and
\* always gives back the conversation's publish slot. Which records are made is
\* PublishFile.tla; here a record is accepted or refused as it may be.
EXTENDS Naturals

CONSTANTS Calls, MaxEdits

VARIABLES disk, edits, call, slot, recorded, holds, deleted
vars == <<disk, edits, call, slot, recorded, holds, deleted>>

None == "none"
Idle == [st |-> "idle", v |-> 0, claim |-> FALSE]

Init ==
  /\ disk = 0 /\ edits = 0
  /\ call = [c \in Calls |-> Idle]
  /\ slot = None
  /\ recorded = {}
  /\ holds = {}
  /\ deleted = FALSE

Edit ==
  /\ edits < MaxEdits /\ edits' = edits + 1 /\ disk' = 1 - disk
  /\ UNCHANGED <<call, slot, recorded, holds, deleted>>

\* The person deletes the conversation: every hold and record goes.
Delete ==
  /\ ~deleted /\ deleted' = TRUE
  /\ holds' = {} /\ recorded' = {}
  /\ UNCHANGED <<disk, edits, call, slot>>

\* The person closes the conversation: its agent is let go, and with it every
\* hold no record names. The conversation stays, and so does what Outputs
\* lists: those bytes stay held. A call still on its way to a record finds
\* its lease ended or its bytes gone and is refused.
Close ==
  /\ ~deleted
  /\ holds' = {h \in holds : h.v \in recorded}
  /\ UNCHANGED <<disk, edits, call, slot, recorded, deleted>>

Acquire(c) ==
  /\ call[c].st = "idle" /\ slot = None /\ ~deleted
  /\ slot' = c
  /\ call' = [call EXCEPT ![c].st = "locked"]
  /\ UNCHANGED <<disk, edits, recorded, holds, deleted>>

Read(c) ==
  /\ call[c].st = "locked"
  /\ LET fresh == ~deleted /\ disk \notin {h.v : h \in holds} IN
       /\ holds' = IF fresh THEN holds \cup {[v |-> disk, by |-> c]} ELSE holds
       /\ call' = [call EXCEPT ![c] = [st |-> "held", v |-> disk, claim |-> fresh]]
  /\ UNCHANGED <<disk, edits, slot, recorded, deleted>>

\* What the call claimed, and only that.
TakeBack(c) == {h \in holds : ~(h.by = c /\ call[c].claim)}

\* Accepted only while the conversation is not deleted and its bytes are
\* held; otherwise, or when the lease or room refuses it, taken back.
Record(c) ==
  /\ call[c].st = "held"
  /\ \/ /\ ~deleted /\ call[c].v \in {h.v : h \in holds}
        /\ recorded' = recorded \cup {call[c].v}
        /\ UNCHANGED holds
     \/ /\ holds' = TakeBack(c)
        /\ UNCHANGED recorded
  /\ call' = [call EXCEPT ![c].st = "done"]
  /\ slot' = None
  /\ UNCHANGED <<disk, edits, deleted>>

Abandon(c) ==
  /\ call[c].st \in {"locked", "held"}
  /\ holds' = IF call[c].st = "held" THEN TakeBack(c) ELSE holds
  /\ slot' = None
  /\ call' = [call EXCEPT ![c].st = "done"]
  /\ UNCHANGED <<disk, edits, recorded, deleted>>

Next ==
  \/ Edit \/ Delete \/ Close
  \/ \E c \in Calls: Acquire(c) \/ Read(c) \/ Record(c) \/ Abandon(c)

\* Bytes stay held only while recorded, or while a call is still on its way
\* to recording them.
HeldOnlyIfRecorded ==
  \A h \in holds:
    h.v \in recorded \/ \E c \in Calls: call[c].st = "held" /\ call[c].v = h.v

\* Everything recorded is still held.
RecordedIsHeld == \A v \in recorded: \E h \in holds: h.v = v

\* The slot is taken only by a call between taking it and answering.
SlotFreed == slot # None => call[slot].st \in {"locked", "held"}

\* After a delete, nothing finished is kept.
NothingAfterDelete == deleted => recorded = {} /\ holds = {}

Spec == Init /\ [][Next]_vars
====
