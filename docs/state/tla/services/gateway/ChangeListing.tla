---- MODULE ChangeListing ----
\* The gateway's listings of one repository root, shared by every request
\* (changes.list, changes.setGuide, set_change_guide, read_changes), and the
\* stored guide. One listing runs at a time and reads the disk as it starts.
\* A request joins only a listing that starts after it arrived. Guide writers
\* hold the root's guide lock from before they wait until they store, so
\* guides are stored in the order their listings ran.
EXTENDS Naturals, TLC

CONSTANTS Reqs, MaxEdits, MaxRuns

VARIABLES disk, run, runs, req, reader, lock, stored, bad
vars == <<disk, run, runs, req, reader, lock, stored, bad>>

None == "none"
Idle == [state |-> "idle", v |-> 0, arrival |-> 0, seq |-> 0, pass |-> FALSE]

Init ==
  /\ disk = 0
  /\ run = [active |-> FALSE, snap |-> 0, seq |-> 0]
  /\ runs = 0
  /\ req = [r \in Reqs |-> Idle]
  /\ reader = "idle"
  /\ lock = None
  /\ stored = 0
  /\ bad = [older |-> FALSE, regress |-> FALSE]

Edit ==
  /\ disk < MaxEdits /\ disk' = disk + 1
  /\ UNCHANGED <<run, runs, req, reader, lock, stored, bad>>

\* A guide written for version v is sent; it first takes the root's guide
\* lock.
Send(r, v) ==
  /\ req[r].state = "idle" /\ v <= disk
  /\ req' = [req EXCEPT ![r] = [Idle EXCEPT !.state = "locking", !.v = v, !.arrival = disk]]
  /\ UNCHANGED <<disk, run, runs, reader, lock, stored, bad>>

Lock(r) ==
  /\ req[r].state = "locking" /\ lock = None
  /\ lock' = r
  /\ req' = [req EXCEPT ![r].state = "waiting"]
  /\ UNCHANGED <<disk, run, runs, reader, stored, bad>>

\* A read (changes.list, read_changes, or the listing changes.readFile never
\* needs) arrives; it takes no lock.
Read ==
  /\ reader = "idle" /\ reader' = "waiting"
  /\ UNCHANGED <<disk, run, runs, req, lock, stored, bad>>

\* A listing starts when someone waits; every waiting request joins it.
Start ==
  /\ ~run.active /\ runs < MaxRuns
  /\ reader = "waiting" \/ \E r \in Reqs: req[r].state = "waiting"
  /\ reader' = IF reader = "waiting" THEN "joined" ELSE reader
  /\ runs' = runs + 1
  /\ run' = [active |-> TRUE, snap |-> disk, seq |-> runs + 1]
  /\ req' = [r \in Reqs |-> IF req[r].state = "waiting"
                            THEN [req[r] EXCEPT !.state = "joined", !.seq = runs + 1]
                            ELSE req[r]]
  /\ UNCHANGED <<disk, lock, stored, bad>>

\* The listing ends and answers every request that joined it.
Finish ==
  /\ run.active
  /\ run' = [run EXCEPT !.active = FALSE]
  /\ req' = [r \in Reqs |-> IF req[r].state = "joined"
                            THEN [req[r] EXCEPT !.state = "checked", !.pass = (req[r].v = run.snap)]
                            ELSE req[r]]
  /\ reader' = IF reader = "joined" THEN "idle" ELSE reader
  /\ UNCHANGED <<disk, runs, lock, stored, bad>>

\* A guide that passed is stored; one that did not is refused revision_moved.
\* Either way the writer lets go of the lock.
Store(r) ==
  /\ req[r].state = "checked" /\ lock = r
  /\ IF req[r].pass
     THEN /\ stored' = req[r].seq
          /\ bad' = [older |-> bad.older \/ req[r].v < req[r].arrival,
                     regress |-> bad.regress \/ req[r].seq < stored]
     ELSE UNCHANGED <<stored, bad>>
  /\ req' = [req EXCEPT ![r] = Idle]
  /\ lock' = None
  /\ UNCHANGED <<disk, run, runs, reader>>

Next ==
  \/ Edit \/ Read \/ Start \/ Finish
  \/ \E r \in Reqs: Lock(r) \/ Store(r) \/ \E v \in 0..MaxEdits: Send(r, v)

\* A stored guide was checked against a listing made after it was sent.
NeverOlderThanArrival == ~bad.older
\* A guide checked against an earlier listing never replaces one checked
\* against a later one.
StoredNeverRegresses == ~bad.regress
\* Only one listing runs per root, and none is left holding a request.
NoOrphanJoined == ~run.active => reader # "joined" /\ \A r \in Reqs: req[r].state # "joined"
\* A request joins only the listing that is running.
JoinedIsRunning == \A r \in Reqs: req[r].state = "joined" => run.active /\ req[r].seq = run.seq

Sym == Permutations(Reqs)
Spec == Init /\ [][Next]_vars
====
