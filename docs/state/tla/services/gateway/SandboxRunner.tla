---- MODULE SandboxRunner -----------------------------------------------------
\* The runner inside one org sandbox instance (P2-6 thread 6a; contract
\* section 9, schema nessa:internal/sandbox-runner/v1). The runner is the one
\* authority over its adopted term and its live runs; the leader learns them
\* only from hello, adopted, started and exited.
\*
\* Leaders are the environment. Each leader l has an epoch and a store
\* incarnation and speaks over its own connection, in order: adopt first,
\* then commands. Several leaders may be connected at once: a deposed leader
\* (a zombie) keeps its connection and keeps sending, and after a restore a
\* leader of another store incarnation may reach the instance. Processes are
\* the adversary: a run's process writes output whenever it is alive, also
\* while its run is being killed, and its kill takes time.
\*
\* Invariants are over the effect log (adoptions, launches, outputs sent,
\* snapshots taken) and over the processes alive in the instance.
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS
  Scenarios  \* the scenarios a page checks, each chosen at Init

\* Design choices. Each is a definition so a negative control is one edit.
AdoptChecksIncarnation == TRUE  \* adopt only the store incarnation the runner booted with
AdoptOnlyUp == TRUE             \* never adopt an epoch below the adopted one
KillOnAdopt == TRUE             \* adopting kills every run below the new epoch
LaunchAtAdoptedEpoch == TRUE    \* launch only from the adopting connection, at the adopted epoch
OneLiveRun == TRUE              \* a launch while a run is live is refused busy
HomeHeldUntilGone == TRUE       \* a launch waits until no run is live or being killed (one native home)
UidHeldUntilGone == TRUE        \* a run's uid stays out of the pool while its run is being killed
HeldByProcesses == TRUE         \* a uid stays out of the pool while any process of it survives
OneSweepInFlight == TRUE        \* a quarantined uid has at most one sweep under way
DropStaleOutput == TRUE         \* output of a run being killed or below the adopted epoch is not sent
UnackedBound == TRUE            \* a run past the unacked bound is killed
QuiesceForSnapshot == TRUE      \* snapshot only with no process alive; no launch until it is done

Boot  == 1                      \* the store incarnation in the bootstrap token
Runs  == {1, 2}
Uids  == {1, 2}
Bound == 1                      \* unacked output frames a run may hold (4 MiB in the code)

VARIABLES
  scenario,  \* chosen at Init, never changes
  adopted,   \* the runner's adopted epoch (0: none yet)
  adopter,   \* the leader whose connection adopted last (0: none)
  heard,     \* leaders whose adopt reached the runner
  run,       \* [Runs -> [st, ep, uid, unacked]]; st in none, live, killing, gone
  procs,     \* processes alive: <<run, uid>>
  sweeps,    \* [Uids -> 0..2] sweeps of the uid under way
  snapping,  \* a snapshot is under way
  exited,    \* the runner exited (a foreign incarnation)
  log        \* the effect log

vars == <<scenario, adopted, adopter, heard, run, procs, sweeps, snapping, exited, log>>

\* Scenarios.
\*   "term":    leaders 1 and 2 of the boot incarnation (2 deposes 1).
\*   "foreign": leader 1 of the boot incarnation, leader 3 of a restored store.
\*   "stream":  leader 1 only; outputs are acked or pile up; snapshots.
\*   "survive": leader 1 only; a process may outlive its run's kill and is swept.
Leaders == CASE scenario = "term" -> {1, 2}
             [] scenario = "foreign" -> {1, 3}
             [] OTHER -> {1}
EpochOf(l) == IF l = 3 THEN 2 ELSE l
IncOf(l)   == IF l = 3 THEN 2 ELSE Boot
Streams    == scenario = "stream"
Survivors  == scenario = "survive"

None == [st |-> "none", ep |-> 0, uid |-> 0, unacked |-> 0]
Live == {r \in Runs : run[r].st = "live"}
\* The runner's quarantine: uids of gone runs whose processes survived.
Quar == {p[2] : p \in {q \in procs : run[q[1]].st = "gone"}}
Held == {run[r].uid : r \in {x \in Runs : IF UidHeldUntilGone
                                             THEN run[x].st \in {"live", "killing"}
                                             ELSE run[x].st = "live"}}
        \cup (IF HeldByProcesses THEN Quar ELSE {})
Busy == {r \in Runs : run[r].st \in {"live", "killing"}}
KillBelow(e) == [r \in Runs |-> IF run[r].st = "live" /\ run[r].ep < e
                                   THEN [run[r] EXCEPT !.st = "killing"] ELSE run[r]]

TypeOK ==
  /\ adopted \in 0..2 /\ adopter \in 0..3 /\ heard \subseteq {1, 2, 3}
  /\ \A r \in Runs : run[r].st \in {"none", "live", "killing", "gone"}
  /\ procs \subseteq Runs \X Uids
  /\ sweeps \in [Uids -> 0..2]
  /\ snapping \in BOOLEAN /\ exited \in BOOLEAN

Init ==
  /\ scenario \in Scenarios
  /\ adopted = 0 /\ adopter = 0 /\ heard = {}
  /\ run = [r \in Runs |-> None]
  /\ procs = {} /\ sweeps = [u \in Uids |-> 0] /\ snapping = FALSE /\ exited = FALSE /\ log = {}

\* A leader's adopt reaches the runner over that leader's connection.
Adopt(l) ==
  /\ ~exited /\ l \in Leaders /\ l \notin heard
  /\ heard' = heard \cup {l}
  /\ IF AdoptChecksIncarnation /\ IncOf(l) # Boot
       THEN \* the instance belongs to a store restored away: kill and exit 0
            /\ exited' = TRUE
            /\ run' = [r \in Runs |-> IF run[r].st = "live" THEN [run[r] EXCEPT !.st = "killing"] ELSE run[r]]
            /\ UNCHANGED <<adopted, adopter, log>>
       ELSE IF AdoptOnlyUp /\ EpochOf(l) < adopted
              THEN \* close that connection; nothing changes
                   UNCHANGED <<adopted, adopter, run, exited, log>>
              ELSE /\ adopted' = EpochOf(l)
                   /\ adopter' = l
                   /\ run' = IF KillOnAdopt THEN KillBelow(EpochOf(l)) ELSE run
                   /\ log' = log \cup {[k |-> "adopt", ep |-> EpochOf(l), inc |-> IncOf(l), from |-> adopted]}
                   /\ UNCHANGED exited
  /\ UNCHANGED <<scenario, procs, sweeps, snapping>>

\* A leader's launch of run r reaches the runner, after that leader's adopt.
Launch(l, r) ==
  /\ ~exited /\ l \in heard /\ run[r].st = "none"
  /\ LaunchAtAdoptedEpoch => (l = adopter /\ EpochOf(l) = adopted)
  /\ OneLiveRun => Live = {}
  /\ HomeHeldUntilGone => Busy = {}
  /\ QuiesceForSnapshot => ~snapping
  /\ \E u \in Uids \ Held :
       /\ run' = [run EXCEPT ![r] = [st |-> "live", ep |-> EpochOf(l), uid |-> u, unacked |-> 0]]
       /\ procs' = procs \cup {<<r, u>>}
       /\ log' = log \cup {[k |-> "launch", ep |-> EpochOf(l), at |-> adopted,
                            clash |-> \E p \in procs : p[2] = u,
                            home |-> Busy # {}]}
  /\ UNCHANGED <<scenario, adopted, adopter, heard, sweeps, snapping, exited>>

\* The adopting leader stops its own live run.
Stop(r) ==
  /\ ~exited /\ run[r].st = "live" /\ run[r].ep = adopted
  /\ run' = [run EXCEPT ![r].st = "killing"]
  /\ UNCHANGED <<scenario, adopted, adopter, heard, procs, sweeps, snapping, exited, log>>

\* cgroup.kill lands: every process of the run's uid is gone; the uid is free.
Reap(r) ==
  /\ run[r].st = "killing"
  /\ procs' = {p \in procs : p[1] # r}
  /\ run' = [run EXCEPT ![r].st = "gone"]
  /\ UNCHANGED <<scenario, adopted, adopter, heard, sweeps, snapping, exited, log>>

\* cgroup.kill lands but a process of the run outlives the kill deadline: the
\* run is gone (cleanup unconfirmed) and the survivor keeps its uid.
ReapPartial(r) ==
  /\ Survivors /\ run[r].st = "killing" /\ \E p \in procs : p[1] = r
  /\ run' = [run EXCEPT ![r].st = "gone"]
  /\ UNCHANGED <<scenario, adopted, adopter, heard, procs, sweeps, snapping, exited, log>>

\* Every tick asks for a sweep of each quarantined uid. A sweep runs on its
\* own and kills whatever holds the uid when it lands.
SweepStart(u) ==
  /\ ~exited /\ u \in Quar
  /\ sweeps[u] < (IF OneSweepInFlight THEN 1 ELSE 2)
  /\ sweeps' = [sweeps EXCEPT ![u] = @ + 1]
  /\ UNCHANGED <<scenario, adopted, adopter, heard, run, procs, snapping, exited, log>>

\* A sweep lands: it kills every process of the uid, reports it confirmed,
\* and the uid returns to the pool. (A sweep a survivor outlives reports
\* unconfirmed and changes nothing; the next tick sweeps again.)
SweepLand(u) ==
  /\ sweeps[u] > 0
  /\ sweeps' = [sweeps EXCEPT ![u] = @ - 1]
  /\ log' = log \cup {[k |-> "sweep", hit |-> \E p \in procs : p[2] = u /\ run[p[1]].st # "gone"]}
  /\ procs' = {p \in procs : p[2] # u}
  /\ UNCHANGED <<scenario, adopted, adopter, heard, run, snapping, exited>>

\* A run's process writes a frame of output; the runner sends it to the
\* adopting leader unless the run is stale, and kills a run past the bound.
Output(r) ==
  /\ ~exited /\ \E u \in Uids : <<r, u>> \in procs
  /\ DropStaleOutput => (run[r].st = "live" /\ run[r].ep = adopted)
  /\ Streams => run[r].unacked <= Bound
  /\ LET n == IF Streams THEN run[r].unacked + 1 ELSE 0 IN
       /\ log' = log \cup {[k |-> "out", ep |-> run[r].ep, at |-> adopted]}
       /\ run' = [run EXCEPT ![r].unacked = n,
                             ![r].st = IF UnackedBound /\ n > Bound /\ @ = "live" THEN "killing" ELSE @]
  /\ UNCHANGED <<scenario, adopted, adopter, heard, procs, sweeps, snapping, exited>>

\* The adopting leader acks a run's output.
Ack(r) ==
  /\ Streams /\ run[r].unacked > 0
  /\ run' = [run EXCEPT ![r].unacked = 0]
  /\ UNCHANGED <<scenario, adopted, adopter, heard, procs, sweeps, snapping, exited, log>>

\* The adopting leader asks for a snapshot; the runner quiesces, archives
\* the workspace and its native store, and answers.
SnapshotStart ==
  /\ Streams /\ ~exited /\ ~snapping /\ adopted > 0
  /\ QuiesceForSnapshot => (procs = {} /\ Live = {})
  /\ snapping' = TRUE
  /\ UNCHANGED <<scenario, adopted, adopter, heard, run, procs, sweeps, exited, log>>

SnapshotDone ==
  /\ snapping
  /\ snapping' = FALSE
  /\ log' = log \cup {[k |-> "snap", busy |-> procs # {}]}
  /\ UNCHANGED <<scenario, adopted, adopter, heard, run, procs, sweeps, exited>>

Next ==
  \/ \E l \in {1, 2, 3} : Adopt(l)
  \/ \E l \in {1, 2, 3}, r \in Runs : Launch(l, r)
  \/ \E r \in Runs : Stop(r) \/ Reap(r) \/ ReapPartial(r) \/ Output(r) \/ Ack(r)
  \/ \E u \in Uids : SweepStart(u) \/ SweepLand(u)
  \/ SnapshotStart \/ SnapshotDone

Spec == Init /\ [][Next]_vars

\* ---- invariants over the effect log and live processes ----

\* The runner adopts only the store incarnation it booted with.
AdoptOnlyBoot == \A x \in log : x.k = "adopt" => x.inc = Boot

\* The adopted epoch never goes down.
AdoptionNeverFalls == \A x \in log : x.k = "adopt" => x.ep >= x.from

\* No run below the adopted epoch is still live: it is being killed or gone.
NoLiveRunBelowAdopted == \A r \in Runs : run[r].st = "live" => run[r].ep >= adopted

\* Every launch happens at the adopted epoch.
LaunchOnlyAtAdopted == \A x \in log : x.k = "launch" => x.ep = x.at

\* A sweep never kills a process of a run that is not gone.
SweepOnlyKillsTheGone == \A x \in log : x.k = "sweep" => ~x.hit

\* At most one run is live at once.
AtMostOneLiveRun == Cardinality(Live) <= 1

\* A new run never gets a uid that a process of another run still holds.
UidNeverShared == \A x \in log : x.k = "launch" => ~x.clash

\* A launch never starts while another run still owns the native home.
HomeNeverShared == \A x \in log : x.k = "launch" => ~x.home

\* Every output frame sent belongs to a run at the adopted epoch.
OutputOnlyAtAdopted == \A x \in log : x.k = "out" => x.ep = x.at

\* A live run never holds more than the bound unacked.
UnackedBounded == \A r \in Runs : run[r].st = "live" => run[r].unacked <= Bound

\* No snapshot is taken while a process can still write the workspace.
SnapshotQuiet == \A x \in log : x.k = "snap" => ~x.busy

\* Witnesses: claims the model must be able to break, so the invariants above
\* are not vacuous.
NoAdoptionAfterChange == \A x \in log : x.k = "adopt" => x.ep = 1
NoForeignExit == ~exited
NoBoundKill == ~(Streams /\ \E r \in Runs : run[r].st \in {"killing", "gone"} /\ run[r].unacked > Bound)
NoUidReuse == ~(run[1].uid = run[2].uid /\ run[1].uid # 0)
NoSnapshot == \A x \in log : x.k # "snap"

\* Witness slot. It holds in the design. A witness probe replaces it.
Witness == TRUE

\* Control scope. The design page leaves it TRUE; a negative control may
\* narrow it to the behaviour its counterexample needs.
ControlScope == TRUE
=============================================================================
