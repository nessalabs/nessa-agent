---- MODULE SandboxLifecycle ---------------------------------------------------
\* One team chat's org sandbox across wake, sleep and a leader change (plan rev 4,
\* contract 8; P2-6). The sandbox controller on the leader owns the sandbox
\* record (SandboxStore, fenced by the leader epoch). The provider only starts
\* and stops instances; our runner inside an instance dials the leader, adopts
\* only higher epochs, and tags every output with the epoch of the command that
\* started its run.
\*
\* Each wake starts a new generation: instance <<chat, gen>>. A provider stop or
\* start is an external effect: it may be delayed without bound and land after
\* a leader change. A wake may time out (a lost wake); the instance it asked
\* for may then come up late (an orphan). The deposed leader 1 may keep running
\* (a zombie): its launch commands and stop asks stay in flight. A run's output
\* may still be in flight after its process was killed.
\*
\* A point-in-time restore of the deployment database (scenario "restore")
\* rolls the sandbox record, with its generation counter, back to T (here:
\* before the first wake) and destroys every instance; the provider retires a
\* destroyed instance key for ever. The key names the lease-store
\* incarnation, which every restore renews: {sandbox}-{inc8}-g{gen}.
\*
\* Invariants are over the EFFECT LOG (outputs the leader committed, provider
\* stops that landed, the disk each launched run started on, the keys each
\* wake asked for) and over the processes alive in instances, which are
\* themselves effects.
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS
  MaxGen,     \* generations a behaviour may start
  Scenarios   \* the scenarios a page checks, each chosen at Init

\* Design choices. Each is a definition so a negative control is one edit.
HelloChecksGen == TRUE       \* leader accepts a runner only of the record's generation
AdoptOnlyUp == TRUE          \* runner refuses a command below its adopted epoch
KillOnAdopt == TRUE          \* runner kills runs below the epoch it adopts
OutputEpochChecked == TRUE   \* leader commits an output only at its own command epoch
SnapshotBeforeStop == TRUE   \* sleep commits the serving disk's snapshot before the stop
FinishRecordedStop == TRUE   \* a new leader finishes a recorded stop before any wake
NewGenPerWake == TRUE        \* every wake starts a new generation
KeyHasIncarnation == TRUE    \* the instance key names the lease-store incarnation

Turns  == {1, 2}
Epochs == {1, 2}
Gens   == 1..MaxGen
States == {"asleep", "waking", "awake", "stopping"}

VARIABLES
  scenario, \* chosen at Init, never changes
  epoch,    \* lease store epoch = every fenced store's fence
  rec,      \* sandbox record [st, gen, snap] (authority: SandboxStore, leader writes)
  inst,     \* [Gens -> {"none","up","gone"}]: provider instances
  asked,    \* generations whose start ask is in flight
  disk,     \* [Gens -> SUBSET Turns]: turns whose work is on that instance's disk
  adopted,  \* [Gens -> 0..2]: the epoch each instance's runner adopted
  alive,    \* runs <<gen, turn, cmdEpoch>> whose processes run
  ran,      \* runs ever started: their output may still be in flight
  cmds,     \* launch commands <<turn, cmdEpoch, gen>> in flight to a runner
  tst,      \* [Turns -> {"none","live","done"}]: turn records
  te,       \* [Turns -> 0..2]: epoch of the turn's current run
  conn,     \* runner connections the current leader accepted
  pend,     \* provider stop asks in flight: <<gen, epoch of the asker>>
  inc,      \* lease-store incarnation of the database the cell names now
  retired,  \* keys the provider destroyed (never usable again)
  log       \* the effect log

vars == <<scenario, epoch, rec, inst, asked, disk, adopted, alive, ran, cmds,
          tst, te, conn, pend, inc, retired, log>>

\* Scenarios.
\*   "cycle": two turns with a sleep between them; no lost wake.
\*   "lost":  one turn; a wake may time out and its instance come up late.
\*   "restore": one turn, no leader change; a restore to T may happen.
Sleeps    == scenario = "cycle"
LoseWakes == scenario = "lost"
Restores  == scenario = "restore"
KeyOf(g)  == <<IF KeyHasIncarnation THEN inc ELSE 1, g>>

Max(a, b) == IF a >= b THEN a ELSE b
LiveNow == {u \in Turns : tst[u] = "live" /\ te[u] = epoch}
Done    == {u \in Turns : tst[u] = "done"}
ServingLiveRun(g) == \E u \in LiveNow : <<g, u, epoch>> \in alive

TypeOK ==
  /\ epoch \in Epochs
  /\ rec.st \in States /\ rec.gen \in 0..MaxGen /\ rec.snap \subseteq Turns
  /\ inst \in [Gens -> {"none", "up", "gone"}]
  /\ adopted \in [Gens -> 0..2]
  /\ alive \subseteq ran
  /\ tst \in [Turns -> {"none", "live", "done"}]

Init ==
  /\ scenario \in Scenarios
  /\ epoch = 1
  /\ rec = [st |-> "asleep", gen |-> 0, snap |-> {}]
  /\ inst = [g \in Gens |-> "none"]
  /\ asked = {}
  /\ disk = [g \in Gens |-> {}]
  /\ adopted = [g \in Gens |-> 0]
  /\ alive = {} /\ ran = {} /\ cmds = {}
  /\ tst = [t \in Turns |-> "none"]
  /\ te = [t \in Turns |-> 0]
  /\ conn = {} /\ pend = {} /\ inc = 1 /\ retired = {} /\ log = {}

\* The current leader decides to wake: a fenced record write, then the start
\* ask. It cannot see stop asks the deposed leader still has in flight.
Wake ==
  /\ rec.st = "asleep"
  /\ LET g == IF NewGenPerWake THEN rec.gen + 1 ELSE 1 IN
       /\ g \in Gens
       /\ rec' = [rec EXCEPT !.st = "waking", !.gen = g]
       /\ asked' = asked \cup {g}
       /\ log' = IF Restores THEN log \cup {[k |-> "ask", retired |-> KeyOf(g) \in retired]} ELSE log
  /\ UNCHANGED <<scenario, epoch, inst, disk, adopted, alive, ran, cmds, tst, te, conn, pend, inc, retired>>

\* A start ask lands (possibly late): the instance comes up restored from the
\* committed snapshot (or a fresh clone when there is none), and its runner
\* has adopted nothing yet.
Start(g) ==
  /\ g \in asked /\ inst[g] # "up"
  /\ inst' = [inst EXCEPT ![g] = "up"]
  /\ disk' = [disk EXCEPT ![g] = rec.snap]
  /\ adopted' = [adopted EXCEPT ![g] = 0]
  /\ asked' = asked \ {g}
  /\ UNCHANGED <<scenario, epoch, rec, alive, ran, cmds, tst, te, conn, pend, log, inc, retired>>

\* Lost wake: the controller gives up waiting for the runner's hello, records
\* the sandbox asleep again and asks the abandoned generation to stop.
WakeTimeout ==
  /\ LoseWakes
  /\ rec.st = "waking" /\ rec.gen \notin conn
  /\ rec' = [rec EXCEPT !.st = "asleep"]
  /\ pend' = pend \cup {<<rec.gen, epoch>>}
  /\ UNCHANGED <<scenario, epoch, inst, asked, disk, adopted, alive, ran, cmds, tst, te, conn, log, inc, retired>>

\* The current leader lists the chat's instances and stops any running one
\* that is not the record's generation.
Sweep(g) ==
  /\ inst[g] = "up" /\ g # rec.gen
  /\ <<g, epoch>> \notin pend
  /\ pend' = pend \cup {<<g, epoch>>}
  /\ UNCHANGED <<scenario, epoch, rec, inst, asked, disk, adopted, alive, ran, cmds, tst, te, conn, log, inc, retired>>

\* An instance's runner dials and says hello; the current leader accepts it
\* and the runner adopts the leader's epoch, killing runs below it.
Hello(g) ==
  /\ inst[g] = "up" /\ g \notin conn
  /\ HelloChecksGen => (g = rec.gen /\ rec.st \in {"waking", "awake"})
  /\ AdoptOnlyUp => epoch >= adopted[g]
  /\ conn' = conn \cup {g}
  /\ adopted' = [adopted EXCEPT ![g] = epoch]
  /\ alive' = IF KillOnAdopt THEN {r \in alive : ~(r[1] = g /\ r[3] < epoch)} ELSE alive
  /\ rec' = IF rec.st = "waking" /\ g = rec.gen THEN [rec EXCEPT !.st = "awake"] ELSE rec
  /\ UNCHANGED <<scenario, epoch, inst, asked, disk, ran, cmds, tst, te, pend, log, inc, retired>>

\* The current leader writes a turn's start record (or adopts an interrupted
\* turn as a new run) and sends the launch command to a runner it accepted.
StartRun(t, g) ==
  /\ rec.st = "awake" /\ g \in conn
  /\ LiveNow = {}
  /\ \/ tst[t] = "none" /\ (t = 1 \/ (Sleeps /\ tst[1] = "done"))
     \/ tst[t] = "live" /\ te[t] < epoch
  /\ tst' = [tst EXCEPT ![t] = "live"]
  /\ te' = [te EXCEPT ![t] = epoch]
  /\ cmds' = cmds \cup {<<t, epoch, g>>}
  /\ UNCHANGED <<scenario, epoch, rec, inst, asked, disk, adopted, alive, ran, conn, pend, log, inc, retired>>

\* A launch command reaches its runner (possibly late, from the deposed
\* leader). The runner refuses one below its adopted epoch.
Deliver(c) ==
  /\ c \in cmds
  /\ LET t == c[1]  e == c[2]  g == c[3] IN
       /\ inst[g] = "up"
       /\ IF AdoptOnlyUp /\ e < adopted[g]
            THEN UNCHANGED <<adopted, alive, ran, log>>
            ELSE /\ adopted' = [adopted EXCEPT ![g] = IF AdoptOnlyUp THEN Max(adopted[g], e) ELSE e]
                 /\ alive' = {r \in alive : ~(KillOnAdopt /\ r[1] = g /\ r[3] < e)} \cup {<<g, t, e>>}
                 /\ ran' = ran \cup {<<g, t, e>>}
                 /\ log' = log \cup {[k |-> "launch", missing |-> Done \ disk[g]]}
  /\ cmds' = cmds \ {c}
  /\ UNCHANGED <<scenario, epoch, rec, inst, asked, disk, tst, te, conn, pend, inc, retired>>

\* A run's process does its turn's work on its instance's disk.
Write(r) ==
  /\ r \in alive /\ r[2] \notin disk[r[1]]
  /\ disk' = [disk EXCEPT ![r[1]] = @ \cup {r[2]}]
  /\ UNCHANGED <<scenario, epoch, rec, inst, asked, adopted, alive, ran, cmds, tst, te, conn, pend, log, inc, retired>>

\* An output of a run (its process may already be dead: the frame was in
\* flight) reaches the current leader over an accepted connection. The
\* leader attributes it to the turn's run at its own epoch on the record's
\* generation; the entry keeps the (generation, command epoch) of the
\* process that really produced it.
Output(r) ==
  /\ r \in ran /\ r[1] \in conn
  /\ OutputEpochChecked => r[3] = epoch
  /\ tst[r[2]] = "live" /\ te[r[2]] = epoch
  /\ log' = log \cup {[k |-> "out", src |-> <<r[1], r[3]>>, ar |-> <<rec.gen, epoch>>]}
  /\ UNCHANGED <<scenario, epoch, rec, inst, asked, disk, adopted, alive, ran, cmds, tst, te, conn, pend, inc, retired>>

\* The current leader ends its live run once its work is done; the runner
\* kills the turn's processes.
EndTurn(t) ==
  /\ t \in LiveNow
  /\ \E g \in Gens : <<g, t, epoch>> \in alive /\ t \in disk[g]
  /\ tst' = [tst EXCEPT ![t] = "done"]
  /\ alive' = {r \in alive : ~(r[2] = t /\ r[3] = epoch)}
  /\ UNCHANGED <<scenario, epoch, rec, inst, asked, disk, adopted, ran, cmds, te, conn, pend, log, inc, retired>>

\* Idle: the serving runner uploads a snapshot; the current leader commits it
\* with "stopping" in one fenced record write, then asks the provider to stop
\* that generation.
Sleep ==
  /\ Sleeps
  /\ rec.st = "awake" /\ rec.gen \in conn
  /\ \A u \in Turns : tst[u] # "live"
  /\ rec' = [rec EXCEPT !.st = "stopping",
                        !.snap = IF SnapshotBeforeStop THEN disk[rec.gen] ELSE rec.snap]
  /\ pend' = pend \cup {<<rec.gen, epoch>>}
  /\ conn' = {}
  /\ UNCHANGED <<scenario, epoch, inst, asked, disk, adopted, alive, ran, cmds, tst, te, log, inc, retired>>

\* A stop ask lands (possibly late, possibly the deposed leader's).
StopLands(p) ==
  /\ p \in pend
  /\ LET g == p[1] IN
       /\ log' = log \cup {[k |-> "stop", hit |-> ServingLiveRun(g), late |-> p[2] < epoch]}
       /\ inst' = [inst EXCEPT ![g] = IF @ = "up" THEN "gone" ELSE @]
       /\ alive' = {r \in alive : r[1] # g}
       /\ conn' = conn \ {g}
  /\ pend' = pend \ {p}
  /\ UNCHANGED <<scenario, epoch, rec, asked, disk, adopted, ran, cmds, tst, te, inc, retired>>

\* The current leader reads the generation at rest and records it asleep.
Settle ==
  /\ rec.st = "stopping"
  /\ inst[rec.gen] # "up"
  /\ rec' = [rec EXCEPT !.st = "asleep"]
  /\ UNCHANGED <<scenario, epoch, inst, asked, disk, adopted, alive, ran, cmds, tst, te, conn, pend, log, inc, retired>>

\* A new leader takes the lease at epoch 2. Leader 1's commands and stop asks
\* stay in flight. The new leader rolls a recorded stop forward first.
Acquire ==
  /\ ~Restores /\ epoch = 1
  /\ epoch' = 2
  /\ conn' = {}
  /\ IF rec.st = "stopping"
       THEN IF FinishRecordedStop
              THEN /\ pend' = pend \cup {<<rec.gen, 2>>}
                   /\ rec' = rec
              ELSE /\ pend' = pend
                   /\ rec' = [rec EXCEPT !.st = "awake"]
       ELSE /\ pend' = pend
            /\ rec' = rec
  /\ UNCHANGED <<scenario, inst, asked, disk, adopted, alive, ran, cmds, tst, te, log, inc, retired>>

\* Point-in-time restore to T: the deployment's schemas are copied back to T
\* in place, with a new incarnation; the record, its generation counter and
\* the turn records are back as they were at T. Every instance is destroyed
\* and its key retired; commands, asks and runner connections of the old
\* incarnation die with it (runners refuse another incarnation: HostedRestore).
Restore ==
  /\ Restores /\ inc = 1 /\ rec.gen >= 1
  /\ retired' = retired \cup {KeyOf(g) : g \in {h \in Gens : h <= rec.gen \/ inst[h] # "none"}}
  /\ inc' = 2
  /\ rec' = [st |-> "asleep", gen |-> 0, snap |-> {}]
  /\ inst' = [g \in Gens |-> "none"]
  /\ asked' = {} /\ disk' = [g \in Gens |-> {}] /\ adopted' = [g \in Gens |-> 0]
  /\ alive' = {} /\ cmds' = {} /\ conn' = {} /\ pend' = {}
  /\ tst' = [t \in Turns |-> "none"] /\ te' = [t \in Turns |-> 0]
  /\ UNCHANGED <<scenario, epoch, ran, log>>

Next ==
  /\ \/ Wake \/ WakeTimeout \/ Sleep \/ Settle \/ Acquire \/ Restore
     \/ \E g \in Gens : Start(g) \/ Hello(g) \/ Sweep(g)
     \/ \E t \in Turns, g \in Gens : StartRun(t, g)
     \/ \E c \in cmds : Deliver(c)
     \/ \E r \in ran : Write(r) \/ Output(r)
     \/ \E t \in Turns : EndTurn(t)
     \/ \E p \in pend : StopLands(p)
  /\ UNCHANGED scenario

Spec == Init /\ [][Next]_vars

\* ---- invariants over the effect log and live processes ----

\* Every committed output came from the run the leader attributes it to: its
\* own epoch's run of that turn, on the record's generation.
CommitFromCurrentRun ==
  \A x \in log : x.k = "out" => x.src = x.ar

\* At most one run's processes are alive in the chat's sandboxes at once.
OneRunAtATime == Cardinality(alive) <= 1

\* No provider stop lands on an instance serving the current leader's live run.
NoStopUnderLiveRun == \A x \in log : x.k = "stop" => ~x.hit

\* Every run starts on a disk that holds the work of every turn already done.
CommittedWorkKept == \A x \in log : x.k = "launch" => x.missing = {}

\* No wake asks the provider for a key it destroyed (the chat could never
\* wake again).
NoRetiredKeyAsked == \A x \in log : x.k = "ask" => ~x.retired

\* Witnesses: claims the model must be able to break, so the invariants above
\* are not vacuous.
NoCommit == \A x \in log : x.k # "out"
NoAdoptedCommit == \A x \in log : x.k = "out" => x.ar[2] = 1
NoRunAfterSleep == ~(tst[2] = "live" /\ rec.gen = 2)
NoLateOrphan == ~(LoseWakes /\ rec.st = "awake" /\ \E g \in Gens : inst[g] = "up" /\ g # rec.gen)
NoLateZombieStop == \A x \in log : x.k = "stop" => ~x.late
NoWakeAfterRestore == ~(inc = 2 /\ rec.st = "awake")

\* Witness slot. It holds in the design. A witness probe replaces it.
Witness == TRUE

\* Control scope. The design page leaves it TRUE; a negative control may
\* narrow it to the behaviour its counterexample needs.
ControlScope == TRUE
=============================================================================
