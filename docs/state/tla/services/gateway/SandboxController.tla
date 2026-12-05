---- MODULE SandboxController -------------------------------------------------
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
\*     destroyed.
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

Work  == {1, 2}
Gens  == 1..MaxGen
Incs  == {1, 2}
Keys  == Incs \X Gens
States == {"absent", "asleep", "waking", "awake", "stopping", "destroying"}

VARIABLES
  scenario, \* chosen at Init, never changes
  inc,      \* the store incarnation the leader holds (a restore renews it)
  rec,      \* the record [st, gen, snap, store] (authority: SandboxStore)
  rev,      \* the record's revision; every write raises it
  atT,      \* the record as the restore point T holds it
  inst,     \* [Keys -> {"none","up","gone"}]
  asked,    \* keys whose create is in flight
  disk,     \* [Keys -> SUBSET Work]
  conn,     \* keys whose runner connection the leader holds
  snapq,    \* snapshot asks in flight: <<key, revision when asked>>
  done,     \* work the chat's turns finished
  wiped,    \* work a reset discarded
  reset,    \* a reset happened (once per behaviour)
  retired,  \* keys the provider destroyed (never usable again)
  deleted,  \* the chat was deleted and its sandbox destroyed
  log       \* the effect log

vars == <<scenario, inc, rec, rev, atT, inst, asked, disk, conn, snapq, done,
          wiped, reset, retired, deleted, log>>

Resets   == scenario = "reset"
Destroys == scenario = "destroy"
Restores == scenario = "restore"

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
  /\ inst \in [Keys -> {"none", "up", "gone"}]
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
  /\ retired = {} /\ deleted = FALSE /\ log = {}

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
  /\ UNCHANGED <<scenario, inc, inst, disk, conn, snapq, done, wiped, reset, retired, deleted>>

\* A create ask lands (possibly late): the instance comes up from the
\* committed snapshot. The provider refuses a key it destroyed.
Start(k) ==
  /\ k \in asked /\ k \notin retired /\ inst[k] = "none"
  /\ inst' = [inst EXCEPT ![k] = "up"]
  /\ disk' = [disk EXCEPT ![k] = rec.snap]
  /\ asked' = asked \ {k}
  /\ UNCHANGED <<scenario, inc, rec, rev, atT, conn, snapq, done, wiped, reset, retired, deleted, log>>

\* A runner dials. The hub accepts it only for the record's key while the
\* record is waking or awake, and only of the leader's incarnation.
Hello(k) ==
  /\ inst[k] = "up" /\ k \notin conn
  /\ k[1] = inc
  /\ AcceptOnlyRecordKey => (k = KeyOf(rec) /\ Live(rec))
  /\ conn' = conn \cup {k}
  /\ IF rec.st = "waking" /\ k = KeyOf(rec)
       THEN Write([rec EXCEPT !.st = "awake"])
       ELSE UNCHANGED <<rec, rev>>
  /\ UNCHANGED <<scenario, inc, atT, inst, asked, disk, snapq, done, wiped, reset, retired, deleted, log>>

\* The wake times out before the runner's hello: the record goes back to
\* sleep and the sweep collects the instance if it comes up late.
WakeTimeout ==
  /\ Current
  /\ rec.st = "waking" /\ KeyOf(rec) \notin conn
  /\ Write([rec EXCEPT !.st = "asleep"])
  /\ UNCHANGED <<scenario, inc, atT, inst, asked, disk, conn, snapq, done, wiped, reset, retired, deleted, log>>

\* A turn runs on an accepted connection and writes its work.
Run(t, k) ==
  /\ rec.st = "awake" /\ k \in conn /\ t \notin done
  /\ AcceptOnlyRecordKey => k = KeyOf(rec)
  /\ log' = log \cup {[k |-> "run", stale |-> disk[k] \cap wiped,
                       missing |-> (done \ wiped) \ disk[k]]}
  /\ disk' = [disk EXCEPT ![k] = @ \cup {t}]
  /\ done' = done \cup {t}
  /\ UNCHANGED <<scenario, inc, rec, rev, atT, inst, asked, conn, snapq, wiped, reset, retired, deleted>>

\* Idle: the leader asks the serving runner for a snapshot, remembering the
\* revision it read.
AskSnapshot ==
  /\ rec.st = "awake" /\ KeyOf(rec) \in conn
  /\ <<KeyOf(rec), rev>> \notin snapq
  /\ snapq' = snapq \cup {<<KeyOf(rec), rev>>}
  /\ UNCHANGED <<scenario, inc, rec, rev, atT, inst, asked, disk, conn, done, wiped, reset, retired, deleted, log>>

\* The snapshot answer arrives, possibly after a reset or a later wake. It
\* commits 'stopping' with the snapshot in one fenced write, or is dropped.
Answer(q) ==
  /\ q \in snapq /\ inst[q[1]] = "up"
  /\ snapq' = snapq \ {q}
  /\ IF IF SnapshotAtRevision THEN q[2] = rev ELSE rec.st = "awake"
       THEN /\ Write([rec EXCEPT !.st = "stopping", !.snap = disk[q[1]]])
            /\ conn' = conn \ {q[1]}
            /\ log' = log \cup {[k |-> "snap", stale |-> disk[q[1]] \cap wiped]}
       ELSE UNCHANGED <<rec, rev, conn, log>>
  /\ UNCHANGED <<scenario, inc, atT, inst, asked, disk, done, wiped, reset, retired, deleted>>

\* The provider reads the stopped generation at rest; the record sleeps.
Settle ==
  /\ rec.st = "stopping"
  /\ inst' = [inst EXCEPT ![KeyOf(rec)] = IF @ = "up" THEN "gone" ELSE @]
  /\ conn' = conn \ {KeyOf(rec)}
  /\ Write([rec EXCEPT !.st = "asleep"])
  /\ UNCHANGED <<scenario, inc, atT, asked, disk, snapq, done, wiped, reset, retired, deleted, log>>

\* The current leader stops any running instance that is not the record's
\* serving key.
Sweep(k) ==
  /\ inst[k] = "up" /\ ~(k = KeyOf(rec) /\ rec.st \in {"waking", "awake", "stopping"})
  /\ inst' = [inst EXCEPT ![k] = "gone"]
  /\ conn' = conn \ {k}
  /\ UNCHANGED <<scenario, inc, rec, rev, atT, asked, disk, snapq, done, wiped, reset, retired, deleted, log>>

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
  /\ UNCHANGED <<scenario, inc, atT, inst, asked, disk, snapq, done, retired, deleted, log>>

\* The chat is deleted: the sandbox is destroyed. Every key it ever asked
\* for is destroyed and retired by the provider.
Destroy ==
  /\ Destroys /\ ~deleted
  /\ rec.st \notin {"absent", "destroying"}
  /\ Write(IF TombstoneOnDestroy
             THEN [rec EXCEPT !.st = "destroying", !.snap = {}]
             ELSE [st |-> "absent", gen |-> 0, snap |-> {}, store |-> rec.store])
  /\ retired' = retired \cup {k \in Keys : k[2] <= rec.gen /\ k[1] = rec.store}
  /\ inst' = [k \in Keys |-> IF inst[k] = "up" THEN "gone" ELSE inst[k]]
  /\ conn' = {} /\ asked' = {} /\ snapq' = {}
  /\ deleted' = TRUE
  /\ UNCHANGED <<scenario, inc, atT, disk, done, wiped, reset, log>>

\* Point-in-time restore to T: the record is copied back as T holds it,
\* under a new incarnation, with the turn records as T holds them (no turn
\* had finished at T); every instance is destroyed and its key retired.
Restore ==
  /\ Restores /\ inc = 1 /\ rec.gen >= 2
  /\ inc' = 2
  /\ rec' = atT
  /\ rev' = rev + 1
  /\ retired' = retired \cup {k \in Keys : k[1] = inc /\ (inst[k] # "none" \/ k[2] <= rec.gen)}
  /\ inst' = [k \in Keys |-> IF inst[k] = "up" THEN "gone" ELSE inst[k]]
  /\ conn' = {} /\ asked' = {} /\ snapq' = {}
  /\ done' = {}
  /\ UNCHANGED <<scenario, atT, disk, wiped, reset, deleted, log>>

\* The leader rolls forward a record written under another incarnation: it
\* sleeps, keeping its snapshot, and its next wake uses a key of the
\* leader's incarnation.
RollForward ==
  /\ RollForwardStore
  /\ rec.store # inc /\ rec.st # "absent"
  /\ Write([rec EXCEPT !.st = "asleep", !.store = inc])
  /\ UNCHANGED <<scenario, inc, atT, inst, asked, disk, conn, snapq, done, wiped, reset, retired, deleted, log>>

Next ==
  /\ \/ Wake \/ WakeTimeout \/ AskSnapshot \/ Settle \/ Reset \/ Destroy
     \/ Restore \/ RollForward
     \/ \E k \in Keys : Start(k) \/ Hello(k) \/ Sweep(k)
     \/ \E t \in Work, k \in Keys : Run(t, k)
     \/ \E q \in snapq : Answer(q)
  /\ UNCHANGED scenario

Spec == Init /\ [][Next]_vars

\* ---- invariants over the effect log ----

\* No run after a reset starts on a disk that holds work the reset
\* discarded, and no snapshot committed after it holds that work.
ResetForgets == \A x \in log : x.k \in {"run", "snap"} => x.stale = {}

\* Every run starts on a disk that holds every turn's work since the last
\* reset.
CommittedWorkKept == \A x \in log : x.k = "run" => x.missing = {}

\* No wake asks the provider for a key it destroyed.
NoRetiredKeyAsked == \A x \in log : x.k = "ask" => ~x.retired

\* Nothing wakes a deleted chat's sandbox.
NoWakeAfterDelete == \A x \in log : x.k = "ask" => ~x.deleted

\* Witnesses: claims the model must be able to break, so the invariants above
\* are not vacuous.
NoRunAfterReset == ~(wiped # {} /\ \E x \in log : x.k = "run" /\ x.missing = {} /\ done \ wiped # {})
NoSleepCommitted == ~(rec.st = "asleep" /\ rec.snap # {})
NoWakeAfterRestore == ~(inc = 2 /\ rec.st = "awake")
NoLateHelloAfterReset == ~(wiped # {} /\ \E k \in Keys : inst[k] = "up" /\ k # KeyOf(rec))

\* Witness slot. It holds in the design. A witness probe replaces it.
Witness == TRUE

\* Control scope. The design page leaves it TRUE; a negative control may
\* narrow it to the behaviour its counterexample needs.
ControlScope == TRUE
=============================================================================
