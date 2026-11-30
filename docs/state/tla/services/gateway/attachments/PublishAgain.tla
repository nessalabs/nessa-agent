---- MODULE PublishAgain ----
\* Publishing the same bytes again, for one file name, under one live
\* lease (PublishFile.tla checks leases and ordering). The file changes back
\* and forth between two contents. Bytes already the name's newest record
\* are not recorded again; any other publish appends a record. Outputs
\* shows the newest record of the name.
EXTENDS Naturals, Sequences

CONSTANTS Calls, MaxLease, MaxEdits, MaxReads, Cap

VARIABLES lease, disk, edits, call, slot, reads, records, last, bad
vars == <<lease, disk, edits, call, slot, reads, records, last, bad>>

None == "none"
Idle == [st |-> "idle", lease |-> 0, v |-> 0, at |-> 0]

Init ==
  /\ lease = [id |-> 1, live |-> TRUE]
  /\ disk = 0 /\ edits = 0
  /\ call = [c \in Calls |-> Idle]
  /\ slot = None
  /\ reads = 0
  /\ records = <<>>
  /\ last = None
  /\ bad = FALSE

\* The agent or the person rewrites the file, to new bytes or back.
Edit ==
  /\ edits < MaxEdits /\ edits' = edits + 1 /\ disk' = 1 - disk
  /\ UNCHANGED <<lease, call, slot, reads, records, last, bad>>

EndLease ==
  /\ lease.live /\ lease' = [lease EXCEPT !.live = FALSE]
  /\ UNCHANGED <<disk, edits, call, slot, reads, records, last, bad>>

NewLease ==
  /\ ~lease.live /\ lease.id < MaxLease
  /\ lease' = [id |-> lease.id + 1, live |-> TRUE]
  /\ UNCHANGED <<disk, edits, call, slot, reads, records, last, bad>>

Admit(c) ==
  /\ call[c].st = "idle" /\ lease.live
  /\ call' = [call EXCEPT ![c] = [@ EXCEPT !.st = "admitted", !.lease = lease.id]]
  /\ UNCHANGED <<lease, disk, edits, slot, reads, records, last, bad>>

\* One publish at a time per conversation, from reading to the answer.
Acquire(c) ==
  /\ call[c].st = "admitted" /\ slot = None /\ reads < MaxReads
  /\ slot' = c
  /\ call' = [call EXCEPT ![c].st = "locked"]
  /\ UNCHANGED <<lease, disk, edits, reads, records, last, bad>>

Read(c) ==
  /\ call[c].st = "locked" /\ reads < MaxReads
  /\ reads' = reads + 1
  /\ call' = [call EXCEPT ![c] = [@ EXCEPT !.st = "read", !.v = disk, !.at = reads + 1]]
  /\ UNCHANGED <<lease, disk, edits, slot, records, last, bad>>

Newest == records[Len(records)]
Same(c) == records # <<>> /\ Newest.v = call[c].v /\ Newest.lease = call[c].lease
Recordable(c) == lease.live /\ lease.id = call[c].lease

Record(c) ==
  /\ call[c].st = "read"
  /\ IF Recordable(c) /\ (Same(c) \/ Len(records) < Cap)
     THEN /\ records' = IF Same(c) THEN records ELSE Append(records,
                [call |-> c, lease |-> call[c].lease, v |-> call[c].v, at |-> call[c].at])
          /\ last' = call[c].v
          /\ bad' = (bad \/ ~lease.live \/ lease.id # call[c].lease)
     ELSE UNCHANGED <<records, last, bad>>
  /\ call' = [call EXCEPT ![c] = Idle]
  /\ slot' = None
  /\ UNCHANGED <<lease, disk, edits, reads>>

Next ==
  \/ Edit \/ EndLease \/ NewLease
  \/ \E c \in Calls: Admit(c) \/ Acquire(c) \/ Read(c) \/ Record(c)

\* Outputs shows the bytes the last answered publish was told were kept.
ShowsLastAnswered == records # <<>> => Newest.v = last

Spec == Init /\ [][Next]_vars
====
