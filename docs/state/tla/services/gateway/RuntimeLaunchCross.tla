-------------------------- MODULE RuntimeLaunchCross --------------------------
\* The owners that decide one conversation start, together (contract C1,
\* C2, C6, C7): HostEnvironment (login-shell capture, single flight),
\* the catalog service (SnapshotId publish under the write guard; here an
\* override that raises the minimum to 2 and blocks version 3), the pin
\* store (setExecutablePath), HostRuntimes (per-agent generation, one probe,
\* the published status) and one conversation start. As built: the SDK takes
\* the catalog's synchronous read guard, runs HostRuntimes::admit, takes the
\* AccountGate lease without waiting (refused while a logout holds the
\* account), spawns, and drops the guard, all in one step, so a publish cannot
\* land between the check and the spawn and never waits on a lease. Files X
\* (on PATH) and Y (the pin target) keep their versions; a file replaced on
\* disk is HostRuntimeLaunch's concern.
EXTENDS Naturals
Files == {"X", "Y"}
Min(s) == IF s = 1 THEN 1 ELSE 2
Blocked(s) == IF s = 1 THEN {} ELSE {3}
InBand(v, s) == v >= Min(s) /\ v \notin Blocked(s)
Compute(v, s) == IF v \in Blocked(s) THEN "blocked" ELSE IF v >= Min(s) THEN "ready" ELSE "outdated"
None == [f |-> "none", v |-> 0, stale |-> TRUE]
NoRun == [f |-> "none", v |-> 0, sx |-> 0, env |-> FALSE, pin |-> "none"]

AdmitAtSpawn == TRUE
LeaseNeverWaits == TRUE
AdmitChecksBlocked == TRUE
AdmitWaitsForEnv == TRUE
PublishBumps == TRUE
PinBumps == TRUE
RecheckRestartsCapture == TRUE

VARIABLES ver, capture, rechecked, snap, pin, probe, pub, fresh, conv, checked, run
vars == <<ver, capture, rechecked, snap, pin, probe, pub, fresh, conv, checked, run>>

Truth == Compute(ver[pin], snap)
Bump(on) == IF on THEN /\ probe' = [probe EXCEPT !.stale = TRUE] /\ fresh' = FALSE
                  ELSE UNCHANGED <<probe, fresh>>
AdmitOk(v, f, s) ==
  /\ f = pin /\ v >= Min(s)
  /\ (AdmitChecksBlocked => v \notin Blocked(s))

Init ==
  /\ ver \in [Files -> 1..3] /\ ver["Y"] = 2
  /\ capture = "inflight" /\ rechecked = FALSE
  /\ snap = 1 /\ pin = "X"
  /\ probe = None /\ pub = [f |-> "none", v |-> 0, st |-> "resolving"] /\ fresh = FALSE
  /\ conv = "idle" /\ checked = 0 /\ run = NoRun

CaptureFinish ==
  /\ capture = "inflight" /\ capture' = "done" /\ Bump(TRUE)
  /\ UNCHANGED <<ver, rechecked, snap, pin, pub, conv, checked, run>>
Recheck ==
  /\ ~rechecked /\ rechecked' = TRUE
  /\ capture' = IF RecheckRestartsCapture THEN "inflight" ELSE "killed"
  /\ Bump(TRUE)
  /\ UNCHANGED <<ver, snap, pin, pub, conv, checked, run>>
GuardHeld == conv = "waiting"
Publish ==
  /\ ~GuardHeld /\ snap = 1 /\ snap' = 2 /\ Bump(PublishBumps)
  /\ UNCHANGED <<ver, capture, rechecked, pin, pub, conv, checked, run>>
SetPin ==
  /\ pin = "X" /\ pin' = "Y" /\ Bump(PinBumps)
  /\ UNCHANGED <<ver, capture, rechecked, snap, pub, conv, checked, run>>
ProbeStart ==
  /\ ~fresh /\ probe = None
  /\ probe' = [f |-> pin, v |-> ver[pin], stale |-> FALSE]
  /\ UNCHANGED <<ver, capture, rechecked, snap, pin, pub, fresh, conv, checked, run>>
ProbeFinish ==
  /\ probe /= None /\ probe' = None
  /\ IF ~probe.stale
       THEN pub' = [f |-> probe.f, v |-> probe.v, st |-> Compute(probe.v, snap)] /\ fresh' = TRUE
       ELSE UNCHANGED <<pub, fresh>>
  /\ UNCHANGED <<ver, capture, rechecked, snap, pin, conv, checked, run>>

\* Under one read guard: admit, a lease that never waits, spawn, guard dropped.
Ready == fresh /\ (AdmitWaitsForEnv => capture = "done")
Started == [f |-> pub.f, v |-> ver[pub.f], sx |-> snap, env |-> capture = "done", pin |-> pin]
AdmitSpawn ==
  /\ conv = "idle" /\ AdmitAtSpawn /\ Ready
  /\ IF ~AdmitOk(pub.v, pub.f, snap) THEN conv' = "refused" /\ UNCHANGED run
     ELSE \/ conv' = "running" /\ run' = Started
          \/ conv' = "refused" /\ UNCHANGED run
          \/ ~LeaseNeverWaits /\ conv' = "waiting" /\ UNCHANGED run
  /\ UNCHANGED <<ver, capture, rechecked, snap, pin, probe, pub, fresh, checked>>
\* The control: a lease that waits (behind a logout) while the read guard is held.
LeaseGranted ==
  /\ conv = "waiting"
  /\ conv' = "running" /\ run' = Started
  /\ UNCHANGED <<ver, capture, rechecked, snap, pin, probe, pub, fresh, checked>>
\* The order the contract forbids: admit, release the guard, then lease and spawn.
EarlyAdmit ==
  /\ conv = "idle" /\ ~AdmitAtSpawn /\ Ready
  /\ IF AdmitOk(pub.v, pub.f, snap)
       THEN conv' = "admitted" /\ checked' = snap
       ELSE conv' = "refused" /\ UNCHANGED checked
  /\ UNCHANGED <<ver, capture, rechecked, snap, pin, probe, pub, fresh, run>>
LeaseThenSpawn ==
  /\ conv = "admitted"
  /\ conv' = "running" /\ run' = [f |-> pub.f, v |-> ver[pub.f], sx |-> snap, env |-> capture = "done", pin |-> pin]
  /\ UNCHANGED <<ver, capture, rechecked, snap, pin, probe, pub, fresh, checked>>

Next == CaptureFinish \/ Recheck \/ Publish \/ SetPin \/ ProbeStart \/ ProbeFinish
        \/ AdmitSpawn \/ LeaseGranted \/ EarlyAdmit \/ LeaseThenSpawn
Spec == Init /\ [][Next]_vars /\ WF_vars(CaptureFinish) /\ WF_vars(ProbeStart) /\ WF_vars(ProbeFinish)
        /\ WF_vars(Publish) /\ WF_vars(LeaseGranted)

TypeOK == /\ snap \in 1..2 /\ pin \in Files /\ capture \in {"inflight", "done", "killed"}
SpawnSatisfiesSnapshot == run /= NoRun => run.v >= Min(run.sx)
BlockNeverBypassed == run /= NoRun => run.v \notin Blocked(run.sx)
SpawnHasCurrentEnv == run /= NoRun => run.env
SpawnRunsPin == run /= NoRun => run.f = run.pin
StatusCurrent == fresh => (pub.f = pin /\ pub.st = Truth)
Converges == <>[](capture = "done" /\ fresh /\ pub.st = Truth)
GuardNeverWaits == conv /= "waiting"
PublishLands == <>(snap = 2)
=============================================================================
