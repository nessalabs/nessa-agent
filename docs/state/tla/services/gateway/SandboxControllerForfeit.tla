---- MODULE SandboxControllerForfeit ------------------------------------------
\* The leader's sandbox controller for one team chat (P2-6 thread 6c): the
\* decisions SandboxLifecycle leaves out. A person resets the sandbox; the chat
\* is deleted and its sandbox destroyed; a point-in-time restore copies back a
\* record written under an older store incarnation. Each is checked with the
\* adversary the design text names:
\*   - a snapshot answer the leader asked for before a reset arrives after it
\*     (a stale async result);
\*   - the reset generation's runner is still connected, or dials late;
\*   - a wake request still in flight reaches a deleted chat;
\*   - a restored record names keys of the old incarnation, which the restore
\*     destroyed;
\*   - the runner's connection drops while its instance runs: the sweep asks
\*     the provider for a snapshot of the disk, and the same runner may dial
\*     again and run turns before that answer lands;
\*   - the provider makes a snapshot only from a connected runner (scenario
\*     "forfeit"): the sweep gives a lost runner's generation up with the
\*     snapshot the record already holds, and the same runner may dial again
\*     before that decision commits.
\*
\* An instance key is <<incarnation, generation>>. Work items are the turns
\* whose work a run wrote on an instance's disk. Invariants are over the
\* EFFECT LOG (each run the leader started, with the disk it started on, and
\* each key a wake asked the provider for).
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS
  MaxGen,     \* generations a behaviour may start
  Scenarios   \* the scenarios a page checks, each chosen at Init

\* Design choices. Each is a definition so a negative control is one edit.
SnapshotAtRevision == TRUE  \* a snapshot answer commits only at the revision it was asked at
AcceptOnlyRecordKey == TRUE \* the hub accepts a hello only for the record's key, waking or awake,
                            \* and a run starts only on that connection
TombstoneOnDestroy == TRUE  \* a destroyed sandbox keeps its record, and nothing wakes it
RollForwardStore == TRUE    \* a record of another incarnation is rewritten asleep under the leader's
HelloTouches == TRUE        \* an accepted hello writes the record, even when it changes nothing else
RunsWaitForSnapshot == TRUE \* no run starts on a connection from the leader's snapshot ask until its stop commits
SnapshotHaltedDisk == TRUE  \* a lost runner's instance that the provider stopped is snapshotted, not settled
ForfeitAtRevision == TRUE   \* a generation is given up only at the revision its runner was found lost at

Work  == {1, 2}
Gens  == 1..MaxGen
Incs  == {1, 2}
Keys  == Incs \X Gens
States == {"absent", "asleep", "waking", "awake", "stopping", "destroying"}
Disked == {"up", "stopped"}

VARIABLES
  scenario, \* chosen at Init, never changes
  inc,      \* the store incarnation the leader holds (a restore renews it)
  rec,      \* the record [st, gen, snap, store] (authority: SandboxStore)
  rev,      \* the record's revision; every write raises it
  atT,      \* the record as the restore point T holds it
  inst,     \* [Keys -> {"none","up","stopped","gone"}]
  asked,    \* keys whose create is in flight
  disk,     \* [Keys -> SUBSET Work]
  conn,     \* keys whose runner connection the leader holds
  snapq,    \* snapshot asks in flight: <<key, revision when asked, the disk taken, by>>;
            \* by "forfeit" it is a give-up in flight and holds the snapshot the record kept
  done,     \* work the chat's turns finished
  wiped,    \* work a reset discarded, or a given-up generation lost
  reset,    \* a reset happened (once per behaviour)
  retired,  \* keys the provider destroyed (never usable again)
  deleted,  \* the chat was deleted and its sandbox destroyed
  dropped,  \* the runner's connection dropped (once per behaviour)
  log       \* the effect log

vars == <<scenario, inc, rec, rev, atT, inst, asked, disk, conn, snapq, done,
          wiped, reset, retired, deleted, dropped, log>>

Resets   == scenario = "reset"
Destroys == scenario = "destroy"
Restores == scenario = "restore"
Losts    == scenario \in {"lost", "forfeit"}
Forfeits == scenario = "forfeit"

KeyOf(r) == <<r.store, r.gen>>
\* The controller decides only on a record of its own incarnation; it rolls
\* any other record forward first.
Current  == RollForwardStore => rec.store = inc
Live(r)  == r.st \in {"waking", "awake"}

TypeOK ==
  /\ reset \in BOOLEAN
  /\ inc \in Incs
  /\ rec.st \in States /\ rec.gen \in 0..MaxGen /\ rec.snap \subseteq Work
  /\ rec.store \in Incs
  /\ inst \in [Keys -> {"none", "up", "stopped", "gone"}]
  /\ conn \subseteq Keys /\ retired \subseteq Keys
  /\ done \subseteq Work /\ wiped \subseteq Work

Init ==
  /\ scenario \in Scenarios
  /\ inc = 1
  /\ rec = [st |-> "absent", gen |-> 0, snap |-> {}, store |-> 1]
  /\ rev = 0
  /\ atT = rec
  /\ inst = [k \in Keys |-> "none"]
  /\ asked = {}
  /\ disk = [k \in Keys |-> {}]
  /\ conn = {} /\ snapq = {} /\ done = {} /\ wiped = {} /\ reset = FALSE
  /\ retired = {} /\ deleted = FALSE /\ dropped = FALSE /\ log = {}

Write(r) == /\ rec' = r /\ rev' = rev + 1

\* A message or an owed turn wakes the chat: one fenced write of the next
\* generation, then the create ask. A deleted chat's late wake request lands
\* here too.
Wake ==
  /\ Current
  /\ rec.st \in {"absent", "asleep"}
  /\ rec.gen + 1 \in Gens
  /\ LET r == [rec EXCEPT !.st = "waking", !.gen = rec.gen + 1] IN
       /\ Write(r)
       /\ asked' = asked \cup {KeyOf(r)}
       /\ log' = log \cup {[k |-> "ask", retired |-> KeyOf(r) \in retired, deleted |-> deleted]}
       /\ atT' = IF rev = 0 THEN r ELSE atT
  /\ UNCHANGED <<scenario, inc, inst, disk, conn, snapq, done, wiped, reset, retired, deleted, dropped>>

\* A create ask lands (possibly late): the instance comes up from the
\* committed snapshot. The provider refuses a key it destroyed.
Start(k) ==
  /\ k \in asked /\ k \notin retired /\ inst[k] = "none"
  /\ inst' = [inst EXCEPT ![k] = "up"]
  /\ disk' = [disk EXCEPT ![k] = rec.snap]
  /\ asked' = asked \ {k}
  /\ UNCHANGED <<scenario, inc, rec, rev, atT, conn, snapq, done, wiped, reset, retired, deleted, dropped, log>>

\* A runner dials. The hub accepts it only for the record's key while the
\* record is waking or awake, and only of the leader's incarnation.
Hello(k) ==
  /\ inst[k] = "up" /\ k \notin conn
  /\ k[1] = inc
  /\ AcceptOnlyRecordKey => (k = KeyOf(rec) /\ Live(rec))
  /\ conn' = conn \cup {k}
  /\ IF rec.st = "waking" /\ k = KeyOf(rec)
       THEN Write([rec EXCEPT !.st = "awake"])
       ELSE IF HelloTouches /\ k = KeyOf(rec)
         THEN Write(rec)
         ELSE UNCHANGED <<rec, rev>>
  /\ UNCHANGED <<scenario, inc, atT, inst, asked, disk, snapq, done, wiped, reset, retired, deleted, dropped, log>>

\* The wake times out before the runner's hello: the record goes back to
\* sleep and the sweep collects the instance if it comes up late.
WakeTimeout ==
  /\ Current
  /\ rec.st = "waking" /\ KeyOf(rec) \notin conn
  /\ Write([rec EXCEPT !.st = "asleep"])
  /\ UNCHANGED <<scenario, inc, atT, inst, asked, disk, conn, snapq, done, wiped, reset, retired, deleted, dropped, log>>

\* A turn runs on an accepted connection and writes its work.
Run(t, k) ==
  /\ rec.st = "awake" /\ k \in conn /\ t \notin done
  /\ AcceptOnlyRecordKey => k = KeyOf(rec)
  /\ RunsWaitForSnapshot => ~\E q \in snapq : q[1] = k /\ q[4] = "runner"
  /\ log' = log \cup {[k |-> "run", stale |-> disk[k] \cap wiped,
                       missing |-> (done \ wiped) \ disk[k]]}
  /\ disk' = [disk EXCEPT ![k] = @ \cup {t}]
  /\ done' = done \cup {t}
  /\ UNCHANGED <<scenario, inc, rec, rev, atT, inst, asked, conn, snapq, wiped, reset, retired, deleted, dropped>>

\* Idle: the leader asks the serving runner for a snapshot, remembering the
\* revision it read.
AskSnapshot ==
  /\ rec.st = "awake" /\ KeyOf(rec) \in conn
  /\ snapq = {}
  /\ snapq' = snapq \cup {<<KeyOf(rec), rev, disk[KeyOf(rec)], "runner">>}
  /\ UNCHANGED <<scenario, inc, rec, rev, atT, inst, asked, disk, conn, done, wiped, reset, retired, deleted, dropped, log>>

\* The serving runner's connection drops. Its instance keeps running, or the
\* provider stops it (host maintenance, a reclaimed machine) with its disk.
Drop(k) ==
  /\ Losts /\ k \in conn /\ ~dropped
  /\ conn' = conn \ {k}
  /\ dropped' = TRUE
  /\ inst' \in {inst, [inst EXCEPT ![k] = "stopped"]}
  /\ UNCHANGED <<scenario, inc, rec, rev, atT, asked, disk, snapq, done, wiped, reset, retired, deleted, log>>

\* The runner has been gone past the budget: the sweep asks the provider for
\* a snapshot of the instance's disk, remembering the revision it read. Where
\* only a connected runner can make a snapshot, the sweep decides to give the
\* generation up with the snapshot the record holds, at that revision.
LostRunner ==
  /\ rec.st = "awake" /\ KeyOf(rec) \notin conn
  /\ inst[KeyOf(rec)] \in IF SnapshotHaltedDisk THEN Disked ELSE {"up"}
  /\ snapq = {}
  /\ snapq' = snapq \cup {IF Forfeits
                            THEN <<KeyOf(rec), rev, rec.snap, "forfeit">>
                            ELSE <<KeyOf(rec), rev, disk[KeyOf(rec)], "provider">>}
  /\ UNCHANGED <<scenario, inc, rec, rev, atT, inst, asked, disk, conn, done, wiped, reset, retired, deleted, dropped, log>>

\* The snapshot answer arrives, possibly after a reset or a later wake. It
\* commits 'stopping' with the snapshot in one fenced write, or is dropped.
\* Without the defence: the sweep reads a stopped instance at rest and puts the
\* record to sleep with its older snapshot; the instance is then collected.
LostAtRest ==
  /\ ~SnapshotHaltedDisk
  /\ rec.st = "awake" /\ KeyOf(rec) \notin conn /\ inst[KeyOf(rec)] = "stopped"
  /\ Write([rec EXCEPT !.st = "asleep"])
  /\ inst' = [inst EXCEPT ![KeyOf(rec)] = "gone"]
  /\ UNCHANGED <<scenario, inc, atT, asked, disk, conn, snapq, done, wiped, reset, retired, deleted, dropped, log>>

Answer(q) ==
  /\ q \in snapq /\ q[4] # "forfeit" /\ inst[q[1]] \in Disked
  /\ snapq' = snapq \ {q}
  /\ IF IF SnapshotAtRevision THEN q[2] = rev ELSE rec.st = "awake"
       THEN /\ Write([rec EXCEPT !.st = "stopping", !.snap = q[3]])
            /\ conn' = conn \ {q[1]}
            /\ log' = log \cup {[k |-> "snap", stale |-> q[3] \cap wiped,
                                 missing |-> (done \ wiped) \ q[3]]}
       ELSE UNCHANGED <<rec, rev, conn, log>>
  /\ UNCHANGED <<scenario, inc, atT, inst, asked, disk, done, wiped, reset, retired, deleted, dropped>>

\* The give-up commits: 'stopping' with the snapshot the record held, in one
\* fenced write, and the work this generation did since that snapshot is
\* lost. It is dropped when the record moved since the runner was found lost.
Forfeit(q) ==
  /\ q \in snapq /\ q[4] = "forfeit"
  /\ snapq' = snapq \ {q}
  /\ IF IF ForfeitAtRevision THEN q[2] = rev ELSE rec.st = "awake" /\ q[1] = KeyOf(rec)
       THEN /\ Write([rec EXCEPT !.st = "stopping", !.snap = q[3]])
            /\ conn' = conn \ {q[1]}
            /\ wiped' = wiped \cup (done \ q[3])
            /\ log' = log \cup {[k |-> "forfeit", served |-> q[1] \in conn]}
       ELSE UNCHANGED <<rec, rev, conn, wiped, log>>
  /\ UNCHANGED <<scenario, inc, atT, inst, asked, disk, done, reset, retired, deleted, dropped>>

\* The provider reads the stopped generation at rest; the record sleeps.
Settle ==
  /\ rec.st = "stopping"
  /\ inst' = [inst EXCEPT ![KeyOf(rec)] = IF @ \in Disked THEN "gone" ELSE @]
  /\ conn' = conn \ {KeyOf(rec)}
  /\ Write([rec EXCEPT !.st = "asleep"])
  /\ UNCHANGED <<scenario, inc, atT, asked, disk, snapq, done, wiped, reset, retired, deleted, dropped, log>>

\* The current leader stops any running instance that is not the record's
\* serving key.
Sweep(k) ==
  /\ inst[k] \in Disked /\ ~(k = KeyOf(rec) /\ rec.st \in {"waking", "awake", "stopping"})
  /\ inst' = [inst EXCEPT ![k] = "gone"]
  /\ conn' = conn \ {k}
  /\ UNCHANGED <<scenario, inc, rec, rev, atT, asked, disk, snapq, done, wiped, reset, retired, deleted, dropped, log>>

\* A person resets the sandbox: one fenced write of the record asleep with
\* no snapshot; the generation's connection is closed and its instance
\* destroyed. A later wake starts a fresh generation on an empty disk.
Reset ==
  /\ Resets /\ ~reset
  /\ rec.st \in {"asleep", "waking", "awake"}
  /\ Write([rec EXCEPT !.st = "asleep", !.snap = {}])
  /\ wiped' = done
  /\ reset' = TRUE
  /\ conn' = conn \ {KeyOf(rec)}
  /\ UNCHANGED <<scenario, inc, atT, inst, asked, disk, snapq, done, retired, deleted, dropped, log>>

\* The chat is deleted: the sandbox is destroyed. Every key it ever asked
\* for is destroyed and retired by the provider.
Destroy ==
  /\ Destroys /\ ~deleted
  /\ rec.st \notin {"absent", "destroying"}
  /\ Write(IF TombstoneOnDestroy
             THEN [rec EXCEPT !.st = "destroying", !.snap = {}]
             ELSE [st |-> "absent", gen |-> 0, snap |-> {}, store |-> rec.store])
  /\ retired' = retired \cup {k \in Keys : k[2] <= rec.gen /\ k[1] = rec.store}
  /\ inst' = [k \in Keys |-> IF inst[k] \in Disked THEN "gone" ELSE inst[k]]
  /\ conn' = {} /\ asked' = {} /\ snapq' = {}
  /\ deleted' = TRUE
  /\ UNCHANGED <<scenario, inc, atT, disk, done, wiped, reset, dropped, log>>

\* Point-in-time restore to T: the record is copied back as T holds it,
\* under a new incarnation, with the turn records as T holds them (no turn
\* had finished at T); every instance is destroyed and its key retired.
Restore ==
  /\ Restores /\ inc = 1 /\ rec.gen >= 2
  /\ inc' = 2
  /\ rec' = atT
  /\ rev' = rev + 1
  /\ retired' = retired \cup {k \in Keys : k[1] = inc /\ (inst[k] # "none" \/ k[2] <= rec.gen)}
  /\ inst' = [k \in Keys |-> IF inst[k] \in Disked THEN "gone" ELSE inst[k]]
  /\ conn' = {} /\ asked' = {} /\ snapq' = {}
  /\ done' = {}
  /\ UNCHANGED <<scenario, atT, disk, wiped, reset, deleted, dropped, log>>

\* The leader rolls forward a record written under another incarnation: it
\* sleeps, keeping its snapshot, and its next wake uses a key of the
\* leader's incarnation.
RollForward ==
  /\ RollForwardStore
  /\ rec.store # inc /\ rec.st # "absent"
  /\ Write([rec EXCEPT !.st = "asleep", !.store = inc])
  /\ UNCHANGED <<scenario, inc, atT, inst, asked, disk, conn, snapq, done, wiped, reset, retired, deleted, dropped, log>>

Next ==
  /\ \/ Wake \/ WakeTimeout \/ AskSnapshot \/ LostRunner \/ LostAtRest \/ Settle \/ Reset \/ Destroy
     \/ Restore \/ RollForward
     \/ \E k \in Keys : Start(k) \/ Hello(k) \/ Drop(k) \/ Sweep(k)
     \/ \E t \in Work, k \in Keys : Run(t, k)
     \/ \E q \in snapq : Answer(q) \/ Forfeit(q)
  /\ UNCHANGED scenario

Spec == Init /\ [][Next]_vars

\* ---- invariants over the effect log ----

\* No run after a reset starts on a disk that holds work the reset
\* discarded, and no snapshot committed after it holds that work.
ResetForgets == \A x \in log : x.k \in {"run", "snap"} => x.stale = {}

\* Every run starts on a disk, and every committed snapshot holds, every
\* turn's work since the last reset.
CommittedWorkKept == \A x \in log : x.k \in {"run", "snap"} => x.missing = {}

\* A generation is given up only while its runner is gone: never one whose
\* runner the leader holds a connection to.
ForfeitOnlyLost == \A x \in log : x.k = "forfeit" => ~x.served

\* No wake asks the provider for a key it destroyed.
NoRetiredKeyAsked == \A x \in log : x.k = "ask" => ~x.retired

\* Nothing wakes a deleted chat's sandbox.
NoWakeAfterDelete == \A x \in log : x.k = "ask" => ~x.deleted

\* Witnesses: claims the model must be able to break, so the invariants above
\* are not vacuous.
NoRunAfterReset == ~(wiped # {} /\ \E x \in log : x.k = "run" /\ x.missing = {} /\ done \ wiped # {})
NoSleepCommitted == ~(rec.st = "asleep" /\ rec.snap # {})
NoWakeAfterRestore == ~(inc = 2 /\ rec.st = "awake")
NoLostRunnerSleeps == ~(dropped /\ rec.st = "asleep" /\ rec.snap # {})
NoWakeAfterForfeit == ~((\E x \in log : x.k = "forfeit") /\ rec.st = "awake" /\ KeyOf(rec) \in conn)
NoLateHelloAfterReset == ~(wiped # {} /\ \E k \in Keys : inst[k] = "up" /\ k # KeyOf(rec))

\* Witness slot. It holds in the design. A witness probe replaces it.
Witness == TRUE

\* Control scope. The design page leaves it TRUE; a negative control may
\* narrow it to the behaviour its counterexample needs.
ControlScope == TRUE
=============================================================================
