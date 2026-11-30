---- MODULE ChangeGuideCheck ----
\* The gateway's check of a guide against a fresh listing, for one
\* repository root. One listing runs at a time and reads the disk as it is
\* when it starts. A guide names the version it was written for, which can
\* be any version the writer saw. The check stores it only when that version
\* is the listing's.
EXTENDS Naturals

CONSTANTS MaxEdits

VARIABLES disk, run, request, stored, bad
vars == <<disk, run, request, stored, bad>>

None == 99
NoRun == [active |-> FALSE, snap |-> 0]
NoRequest == [state |-> "none", v |-> 0, arrival |-> 0]

Init ==
  /\ disk = 0 /\ run = NoRun /\ request = NoRequest
  /\ stored = None /\ bad = FALSE

\* The agent or the person edits the repository.
Edit ==
  /\ disk < MaxEdits /\ disk' = disk + 1
  /\ UNCHANGED <<run, request, stored, bad>>

\* A guide written for version v arrives. It waits for the next listing to
\* start.
Arrive(v) ==
  /\ request.state = "none" /\ v <= disk
  /\ request' = [state |-> "waiting", v |-> v, arrival |-> disk]
  /\ UNCHANGED <<disk, run, stored, bad>>

\* A listing starts and every request waiting joins it.
Start ==
  /\ ~run.active
  /\ run' = [active |-> TRUE, snap |-> disk]
  /\ request' = IF request.state = "waiting"
                THEN [request EXCEPT !.state = "joined"] ELSE request
  /\ UNCHANGED <<disk, stored, bad>>

\* The listing ends: its joined request is checked against it.
Finish ==
  /\ run.active /\ run' = NoRun
  /\ IF request.state = "joined"
     THEN /\ request' = NoRequest
          /\ IF request.v = run.snap
             THEN /\ stored' = request.v
                  /\ bad' = (bad \/ request.v < request.arrival)
             ELSE UNCHANGED <<stored, bad>>
     ELSE UNCHANGED <<request, stored, bad>>
  /\ UNCHANGED disk

Next == Edit \/ Start \/ Finish \/ \E v \in 0..MaxEdits: Arrive(v)

\* A stored guide was checked against a listing made after it arrived, so
\* its version is never older than the repository when it was sent.
NeverOlderThanArrival == ~bad
\* What is stored was a real version of the repository.
StoredIsReal == stored # None => stored <= disk

Spec == Init /\ [][Next]_vars
====
