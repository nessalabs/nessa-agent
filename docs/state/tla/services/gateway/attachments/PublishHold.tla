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

VARIABLES disk, edits, call, slot, recorded, holds, deleted, closing, listed
vars == <<disk, edits, call, slot, recorded, holds, deleted, closing, listed>>

None == "none"
Closer == "close"
Idle == [st |-> "idle", v |-> 0, claim |-> FALSE]

Init ==
  /\ disk = 0 /\ edits = 0
  /\ call = [c \in Calls |-> Idle]
  /\ slot = None
  /\ recorded = {}
  /\ holds = {}
  /\ deleted = FALSE
  /\ closing = "idle" /\ listed = {}

Edit ==
  /\ edits < MaxEdits /\ edits' = edits + 1 /\ disk' = 1 - disk
  /\ UNCHANGED <<call, slot, recorded, holds, deleted, closing, listed>>

\* The person deletes the conversation: every hold and record goes.
Delete ==
  /\ ~deleted /\ deleted' = TRUE
  /\ holds' = {} /\ recorded' = {}
  /\ UNCHANGED <<disk, edits, call, slot, closing, listed>>

\* The person closes the conversation: its agent is let go, and with it every
\* hold no record names. The conversation stays, and so does what Outputs
\* lists: those bytes stay held. The close takes the publish slot, reads
\* which files the records list, lets go of every other hold, and gives the
\* slot back. Only a publish records a file, and only with the slot, so
\* nothing is recorded between the read and the release. The read may stop
\* short of records written after the slot was taken, but reaches the end as
\* it stood then, and that end holds every record there is.
\* Taking the slot and reading are one step: with the slot taken nothing
\* can be recorded, so a read made later in the same hold reads the same.
CloseRead ==
  /\ ~deleted /\ closing = "idle" /\ slot = None
  /\ slot' = Closer /\ listed' = recorded /\ closing' = "read"
  /\ UNCHANGED <<disk, edits, call, recorded, holds, deleted>>

CloseRelease ==
  /\ closing = "read"
  /\ holds' = {h \in holds : h.v \in listed}
  /\ slot' = None /\ closing' = "idle" /\ listed' = {}
  /\ UNCHANGED <<disk, edits, call, recorded, deleted>>

\* A close abandoned before it lets go gives the slot back and keeps every hold.
CloseAbandon ==
  /\ closing = "read"
  /\ slot' = None /\ closing' = "idle" /\ listed' = {}
  /\ UNCHANGED <<disk, edits, call, recorded, holds, deleted>>

Acquire(c) ==
  /\ call[c].st = "idle" /\ slot = None /\ ~deleted
  /\ slot' = c
  /\ call' = [call EXCEPT ![c].st = "locked"]
  /\ UNCHANGED <<disk, edits, recorded, holds, deleted, closing, listed>>

Read(c) ==
  /\ call[c].st = "locked"
  /\ LET fresh == ~deleted /\ disk \notin {h.v : h \in holds} IN
       /\ holds' = IF fresh THEN holds \cup {[v |-> disk, by |-> c]} ELSE holds
       /\ call' = [call EXCEPT ![c] = [st |-> "held", v |-> disk, claim |-> fresh]]
  /\ UNCHANGED <<disk, edits, slot, recorded, deleted, closing, listed>>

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
  /\ UNCHANGED <<disk, edits, deleted, closing, listed>>

Abandon(c) ==
  /\ call[c].st \in {"locked", "held"}
  /\ holds' = IF call[c].st = "held" THEN TakeBack(c) ELSE holds
  /\ slot' = None
  /\ call' = [call EXCEPT ![c].st = "done"]
  /\ UNCHANGED <<disk, edits, recorded, deleted, closing, listed>>

Next ==
  \/ Edit \/ Delete \/ CloseRead \/ CloseRelease \/ CloseAbandon
  \/ \E c \in Calls: Acquire(c) \/ Read(c) \/ Record(c) \/ Abandon(c)

\* Bytes stay held only while recorded, or while a call is still on its way
\* to recording them.
HeldOnlyIfRecorded ==
  \A h \in holds:
    h.v \in recorded \/ \E c \in Calls: call[c].st = "held" /\ call[c].v = h.v

\* Everything recorded is still held.
RecordedIsHeld == \A v \in recorded: \E h \in holds: h.v = v

\* The slot is taken only by a call between taking it and answering.
SlotFreed ==
  /\ slot = Closer => closing = "read"
  /\ slot \in Calls => call[slot].st \in {"locked", "held"}

\* After a delete, nothing finished is kept.
NothingAfterDelete == deleted => recorded = {} /\ holds = {}

Spec == Init /\ [][Next]_vars
====
