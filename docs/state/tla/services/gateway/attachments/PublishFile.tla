---- MODULE PublishFile ----
\* An agent's publish_file calls in one conversation, for one file name.
\* Each call is admitted under the lease its turn runs under, waits for the
\* conversation's one publish slot, reads the file as it is then, and asks
\* the conversation to record it. The record is refused unless that same
\* lease is still the latest and live. Outputs shows the newest record of
\* the name. Recording the same bytes again is PublishAgain.tla; what is
\* kept is services/gateway/ArtifactStore.tla.
EXTENDS Naturals, Sequences

CONSTANTS Calls, MaxLease, MaxEdits

VARIABLES lease, disk, call, slot, reads, records, bad
vars == <<lease, disk, call, slot, reads, records, bad>>

None == "none"
Idle == [st |-> "idle", lease |-> 0, v |-> 0, at |-> 0]

Init ==
  /\ lease = [id |-> 1, live |-> TRUE]
  /\ disk = 0
  /\ call = [c \in Calls |-> Idle]
  /\ slot = None
  /\ reads = 0
  /\ records = <<>>
  /\ bad = FALSE

Edit ==
  /\ disk < MaxEdits /\ disk' = disk + 1
  /\ UNCHANGED <<lease, call, slot, reads, records, bad>>

EndLease ==
  /\ lease.live /\ lease' = [lease EXCEPT !.live = FALSE]
  /\ UNCHANGED <<disk, call, slot, reads, records, bad>>

NewLease ==
  /\ ~lease.live /\ lease.id < MaxLease
  /\ lease' = [id |-> lease.id + 1, live |-> TRUE]
  /\ UNCHANGED <<disk, call, slot, reads, records, bad>>

\* Admission: a turn runs under the live lease; the call keeps that lease.
Admit(c) ==
  /\ call[c].st = "idle" /\ lease.live
  /\ call' = [call EXCEPT ![c] = [@ EXCEPT !.st = "admitted", !.lease = lease.id]]
  /\ UNCHANGED <<lease, disk, slot, reads, records, bad>>

\* One publish at a time per conversation, from reading to the answer.
Acquire(c) ==
  /\ call[c].st = "admitted" /\ slot = None
  /\ slot' = c
  /\ call' = [call EXCEPT ![c].st = "locked"]
  /\ UNCHANGED <<lease, disk, reads, records, bad>>

\* The file is read once, as it is now.
Read(c) ==
  /\ call[c].st = "locked"
  /\ reads' = reads + 1
  /\ call' = [call EXCEPT ![c] = [@ EXCEPT !.st = "read", !.v = disk, !.at = reads + 1]]
  /\ UNCHANGED <<lease, disk, slot, records, bad>>

\* Recorded only under the call's own lease, still the latest and live.
Recordable(c) == lease.live /\ lease.id = call[c].lease

Record(c) ==
  /\ call[c].st = "read"
  /\ IF Recordable(c)
     THEN /\ records' = Append(records,
                [lease |-> call[c].lease, v |-> call[c].v, at |-> call[c].at])
          /\ bad' = (bad \/ ~lease.live \/ lease.id # call[c].lease)
     ELSE UNCHANGED <<records, bad>>
  /\ call' = [call EXCEPT ![c].st = "done"]
  /\ slot' = None
  /\ UNCHANGED <<lease, disk, reads>>

Next ==
  \/ Edit \/ EndLease \/ NewLease
  \/ \E c \in Calls: Admit(c) \/ Acquire(c) \/ Read(c) \/ Record(c)

Newest == records[Len(records)]

\* Every record was made under the lease its call was admitted under, while
\* that lease was the latest and live.
RecordedUnderItsLease == ~bad

\* Outputs never shows an older read that finished recording later.
ShowsNewestRead ==
  records # <<>> => \A i \in 1..Len(records): records[i].at <= Newest.at

Spec == Init /\ [][Next]_vars
====
