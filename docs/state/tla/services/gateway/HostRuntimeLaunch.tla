--------------------------- MODULE HostRuntimeLaunch ---------------------------
\* One agent's resolved program and the start of one conversation process
\* (contract C1, C2, C6, C7). The program is file "X" (found on PATH)
\* unless a pin names file "Y". A version probe reads the file's version and
\* identity (device, inode, size, modified time). HostRuntimes::admit runs at
\* spawn, under the catalog read guard: it takes the verified entry, checks
\* that the entry is for the current pin, that the file still has the
\* identity that was verified, that the version satisfies the current
\* snapshot, and that the launch environment of the current capture is
\* ready. For a wrapped agent (Claude, Codex) Nessa starts node; the adapter
\* starts the CLI at session creation, and the identity and the current
\* snapshot are checked again there (the snapshot re-check is part of
\* contract C1: without it a block published between the
\* node spawn and session creation is bypassed). The residual window between that check and the adapter's exec is
\* accepted (C1) and is not modelled: the check and the exec are one step.
\* Inputs that bump the agent's generation drop the probe in flight.
EXTENDS Naturals
CONSTANTS MaxChanges
Files == {"X", "Y"}
Versions == 0..3
None == [f |-> "none", v |-> 9, id |-> 9]
Min(s) == IF s = 1 THEN 1 ELSE 2
Blocked(s) == IF s = 1 THEN {} ELSE {3}
Satisfies(v, s) == v /= 0 /\ v >= Min(s) /\ v \notin Blocked(s)

CheckPin == TRUE
CheckIdentityAtSpawn == TRUE
CheckIdentityAtSession == TRUE
CheckSnapshotAtSession == TRUE
CheckSnapshotAtSpawn == TRUE
CheckEnvAtSpawn == TRUE

VARIABLES ver, fid, pin, snap, envCur, probe, verified, running, cli, changes
vars == <<ver, fid, pin, snap, envCur, probe, verified, running, cli, changes>>
NoRun == [f |-> "none", v |-> 9, s |-> 9, env |-> FALSE, pin |-> "none", id |-> 9]
NoCli == [v |-> 9, s |-> 9]

Bump == probe' = None

Init ==
  /\ ver \in [Files -> Versions] /\ ver["Y"] = 2
  /\ fid = [f \in Files |-> 0] /\ pin = "X" /\ snap = 1 /\ envCur = TRUE
  /\ probe = None /\ verified = None /\ running = NoRun /\ cli = NoCli
  /\ changes = 0
ProbeStart ==
  /\ verified = None /\ probe = None
  /\ probe' = [f |-> pin, v |-> ver[pin], id |-> fid[pin]]
  /\ UNCHANGED <<ver, fid, pin, snap, envCur, verified, running, cli, changes>>
ProbeFinish ==
  /\ probe /= None /\ probe' = None /\ verified' = probe
  /\ UNCHANGED <<ver, fid, pin, snap, envCur, running, cli, changes>>
FileChange ==
  /\ changes < MaxChanges
  /\ ver' \in [Files -> Versions] /\ ver'["Y"] = ver["Y"] /\ ver'["X"] /= ver["X"]
  /\ fid' = [fid EXCEPT !["X"] = @ + 1] /\ changes' = changes + 1
  /\ UNCHANGED <<pin, snap, envCur, probe, verified, running, cli>>
Publish ==
  /\ snap = 1 /\ snap' = 2 /\ Bump
  /\ UNCHANGED <<ver, fid, pin, envCur, verified, running, cli, changes>>
SetPin ==
  /\ pin = "X" /\ pin' = "Y" /\ Bump
  /\ verified' = IF CheckPin THEN None ELSE verified
  /\ UNCHANGED <<ver, fid, snap, envCur, running, cli, changes>>
Recheck ==
  /\ envCur /\ envCur' = FALSE /\ Bump /\ verified' = None
  /\ UNCHANGED <<ver, fid, pin, snap, running, cli, changes>>
CaptureDone ==
  /\ ~envCur /\ envCur' = TRUE /\ Bump
  /\ UNCHANGED <<ver, fid, pin, snap, verified, running, cli, changes>>
Admitted ==
  /\ (CheckPin => verified.f = pin)
  /\ (CheckIdentityAtSpawn => verified.id = fid[verified.f])
  /\ (CheckSnapshotAtSpawn => Satisfies(verified.v, snap))
  /\ (CheckEnvAtSpawn => envCur)
Spawn ==
  /\ running = NoRun /\ verified /= None
  /\ IF Admitted
       THEN /\ running' = [f |-> verified.f, v |-> ver[verified.f], s |-> snap,
                           env |-> envCur, pin |-> pin, id |-> verified.id]
            /\ UNCHANGED verified
       ELSE /\ verified.id /= fid[verified.f] /\ verified' = None /\ UNCHANGED running
  /\ UNCHANGED <<ver, fid, pin, snap, envCur, probe, cli, changes>>
SessionNew ==
  /\ running /= NoRun /\ cli = NoCli
  /\ IF /\ (CheckIdentityAtSession => fid[running.f] = running.id)
        /\ (CheckSnapshotAtSession => Satisfies(running.v, snap))
       THEN cli' = [v |-> ver[running.f], s |-> snap] /\ UNCHANGED <<running, verified>>
       ELSE running' = NoRun /\ verified' = None /\ UNCHANGED cli
  /\ UNCHANGED <<ver, fid, pin, snap, envCur, probe, changes>>
Exit ==
  /\ running /= NoRun /\ running' = NoRun /\ cli' = NoCli
  /\ UNCHANGED <<ver, fid, pin, snap, envCur, probe, verified, changes>>
Next == ProbeStart \/ ProbeFinish \/ FileChange \/ Publish \/ SetPin \/ Recheck
        \/ CaptureDone \/ Spawn \/ SessionNew \/ Exit
Spec == Init /\ [][Next]_vars

TypeOK == ver \in [Files -> Versions] /\ snap \in 1..2 /\ pin \in Files
LaunchVerified == running /= NoRun => Satisfies(running.v, running.s)
LaunchRunsPinnedFile == running /= NoRun => running.f = running.pin
LaunchHasCapturedEnv == running /= NoRun => running.env
CliIsVerified == cli /= NoCli => cli.v = running.v
CliSatisfiesSnapshotAtExec == cli /= NoCli => Satisfies(cli.v, cli.s)
VerifiedIsCurrent == (verified /= None /\ verified.f = pin /\ verified.id = fid[pin]) => verified.v = ver[pin]
=============================================================================
