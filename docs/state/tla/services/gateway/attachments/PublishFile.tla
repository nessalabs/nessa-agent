---- MODULE PublishFile ----
\* An agent's publish_file calls in one conversation, for one file name.
\* Each call is admitted under the lease its turn runs under, waits for the
\* conversation's one publish slot, reads the file as it is then, keeps the
\* bytes, and asks the conversation to record them. The record is refused
\* unless that same lease is still the latest and live, and a refused record
\* takes its bytes back. Outputs shows the newest record of the name.
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS Calls, MaxLease, MaxEdits

VARIABLES lease, disk, call, slot, reads, records, holds, bad
vars == <<lease, disk, call, slot, reads, records, holds, bad>>

None == "none"
Idle == [st |-> "idle", lease |-> 0, v |-> 0, at |-> 0]

Init ==
  /\ lease = [id |-> 1, live |-> TRUE]
  /\ disk = 0
  /\ call = [c \in Calls |-> Idle]
  /\ slot = None
  /\ reads = 0
  /\ records = <<>>
  /\ holds = {}
  /\ bad = FALSE

\* The agent or the person rewrites the file.
Edit ==
  /\ disk < MaxEdits /\ disk' = disk + 1
  /\ UNCHANGED <<lease, call, slot, reads, records, holds, bad>>

\* The agent stops: its lease ends.
EndLease ==
  /\ lease.live /\ lease' = [lease EXCEPT !.live = FALSE]
  /\ UNCHANGED <<disk, call, slot, reads, records, holds, bad>>

\* The agent opens again under a new lease.
NewLease ==
  /\ ~lease.live /\ lease.id < MaxLease
  /\ lease' = [id |-> lease.id + 1, live |-> TRUE]
  /\ UNCHANGED <<disk, call, slot, reads, records, holds, bad>>

\* Admission: a turn runs under the live lease; the call keeps that lease.
Admit(c) ==
  /\ call[c].st = "idle" /\ lease.live
  /\ call' = [call EXCEPT ![c] = [@ EXCEPT !.st = "admitted", !.lease = lease.id]]
  /\ UNCHANGED <<lease, disk, slot, reads, records, holds, bad>>

\* One publish at a time per conversation, from read to record.
Acquire(c) ==
  /\ call[c].st = "admitted" /\ slot = None
  /\ slot' = c
  /\ call' = [call EXCEPT ![c].st = "locked"]
  /\ UNCHANGED <<lease, disk, reads, records, holds, bad>>

\* The file is read once, as it is now, and its bytes are kept, pending
\* the conversation's record.
Read(c) ==
  /\ call[c].st = "locked"
  /\ reads' = reads + 1
  /\ holds' = holds \cup {c}
  /\ call' = [call EXCEPT ![c] = [@ EXCEPT !.st = "held", !.v = disk, !.at = reads + 1]]
  /\ UNCHANGED <<lease, disk, slot, records, bad>>

\* The conversation records it only under the call's own lease, still the
\* latest and live; otherwise the bytes are taken back.
Recordable(c) == lease.live /\ lease.id = call[c].lease

Record(c) ==
  /\ call[c].st = "held"
  /\ IF Recordable(c)
     THEN /\ records' = Append(records,
                [call |-> c, lease |-> call[c].lease, v |-> call[c].v, at |-> call[c].at])
          /\ bad' = (bad \/ ~lease.live \/ lease.id # call[c].lease)
          /\ UNCHANGED holds
     ELSE /\ holds' = holds \ {c}
          /\ UNCHANGED <<records, bad>>
  /\ call' = [call EXCEPT ![c].st = "done"]
  /\ slot' = None
  /\ UNCHANGED <<lease, disk, reads>>

Next ==
  \/ Edit \/ EndLease \/ NewLease
  \/ \E c \in Calls: Admit(c) \/ Acquire(c) \/ Read(c) \/ Record(c)

Recorded(c) == \E i \in 1..Len(records): records[i].call = c

\* Outputs: the newest record of the name.
Shown == IF records = <<>> THEN {} ELSE {records[Len(records)]}

\* Every record was made under the lease its call was admitted under, while
\* that lease was the latest and live.
RecordedUnderItsLease == ~bad

\* A finished call keeps bytes only when the conversation recorded them.
HeldOnlyIfRecorded ==
  \A c \in Calls: (call[c].st = "done" /\ c \in holds) => Recorded(c)

\* Outputs shows the bytes of the newest recorded read, never an older read
\* that finished recording later.
ShowsNewestRead ==
  \A s \in Shown: \A i \in 1..Len(records): records[i].at <= s.at

\* Outputs shows one entry for the name.
OneEntryPerName == Cardinality(Shown) <= 1

Spec == Init /\ [][Next]_vars
====
