--------------------------- MODULE HostRuntimeLaunch ---------------------------
\* One agent's resolved program and the start of one conversation process
\* (contract C1, C2, C6, C7; HOSTRT-042). The program is found under the name
\* "X" on PATH, which resolves to file "A" (a link, as a version manager or a
\* launcher that serves several tools makes), unless a pin names file "Y".
\* The link can be moved to file "B", another tool that does not answer as
\* the agent (version 0). A version probe asks by the name and records the
\* name, the file it resolved to, and that file's version and identity
\* (device, inode, size, modified time; distinct files never share one).
\* HostRuntimes::admit runs at spawn, under the catalog read guard: it takes
\* the verified entry, checks that the entry is for the current pin, that the
\* name still resolves to the verified file with the identity that was
\* verified, that the version satisfies the current snapshot, and that the
\* launch environment of the current capture is ready. The process is started
\* by the name, so a launcher sees the name it dispatches on. For a wrapped
\* agent (Claude, Codex) Nessa starts node; the adapter starts the CLI by the
\* same name at session creation, and the name, the identity and the current
\* snapshot are checked again there (the snapshot re-check is part of
\* contract C1: without it a block published between the
\* node spawn and session creation is bypassed). The residual window between that check and the adapter's exec is
\* accepted (C1) and is not modelled: the check and the exec are one step.
\* Inputs that bump the agent's generation drop the probe in flight.
EXTENDS Naturals
CONSTANTS MaxChanges
Names == {"X", "Y"}
Files == {"A", "B", "Y"}
Versions == 0..3
None == [f |-> "none", t |-> "none", v |-> 9, id |-> 9]
Min(s) == IF s = 1 THEN 1 ELSE 2
Blocked(s) == IF s = 1 THEN {} ELSE {3}
Satisfies(v, s) == v /= 0 /\ v >= Min(s) /\ v \notin Blocked(s)

CheckPin == TRUE
CheckIdentityAtSpawn == TRUE
CheckIdentityAtSession == TRUE
CheckLinkAtSpawn == TRUE
CheckLinkAtSession == TRUE
CheckSnapshotAtSession == TRUE
CheckSnapshotAtSpawn == TRUE
CheckEnvAtSpawn == TRUE
CheckFileAfterAnswer == TRUE
SpawnByName == TRUE

VARIABLES ver, fid, link, pin, snap, envCur, probe, verified, running, cli, changes
vars == <<ver, fid, link, pin, snap, envCur, probe, verified, running, cli, changes>>
NoRun == [n |-> "none", t |-> "none", v |-> 9, s |-> 9, env |-> FALSE, pin |-> "none", id |-> 9]
NoCli == [v |-> 9, s |-> 9]

Resolve(n) == IF n = "X" THEN link ELSE n
Bump == probe' = None

Init ==
  /\ ver \in [Files -> Versions] /\ ver["A"] /= 0 /\ ver["Y"] = 2 /\ ver["B"] = 0
  /\ fid = [f \in Files |-> IF f = "A" THEN 0 ELSE IF f = "B" THEN 10 ELSE 20]
  /\ link = "A" /\ pin = "X" /\ snap = 1 /\ envCur = TRUE
  /\ probe = None /\ verified = None /\ running = NoRun /\ cli = NoCli
  /\ changes = 0
ProbeStart ==
  /\ verified = None /\ probe = None
  /\ probe' = [f |-> pin, t |-> Resolve(pin), v |-> 9, id |-> fid[Resolve(pin)]]
  /\ UNCHANGED <<ver, fid, link, pin, snap, envCur, verified, running, cli, changes>>
StillSame(p) == Resolve(p.f) = p.t /\ fid[p.t] = p.id
ProbeFinish ==
  /\ probe /= None /\ probe' = None
  /\ verified' = IF CheckFileAfterAnswer => StillSame(probe)
                    THEN [probe EXCEPT !.v = ver[Resolve(probe.f)]]
                    ELSE None
  /\ UNCHANGED <<ver, fid, link, pin, snap, envCur, running, cli, changes>>
FileChange ==
  /\ changes < MaxChanges
  /\ ver' \in [Files -> Versions] /\ ver'["Y"] = ver["Y"] /\ ver'["B"] = ver["B"]
  /\ ver'["A"] /= ver["A"]
  /\ fid' = [fid EXCEPT !["A"] = @ + 1] /\ changes' = changes + 1
  /\ UNCHANGED <<link, pin, snap, envCur, probe, verified, running, cli>>
Retarget ==
  /\ changes < MaxChanges /\ link = "A" /\ (verified /= None \/ probe /= None) /\ cli = NoCli
  /\ link' = "B" /\ changes' = changes + 1
  /\ UNCHANGED <<ver, fid, pin, snap, envCur, probe, verified, running, cli>>
Publish ==
  /\ snap = 1 /\ snap' = 2 /\ Bump
  /\ UNCHANGED <<ver, fid, link, pin, envCur, verified, running, cli, changes>>
SetPin ==
  /\ pin = "X" /\ pin' = "Y" /\ Bump
  /\ verified' = IF CheckPin THEN None ELSE verified
  /\ UNCHANGED <<ver, fid, link, snap, envCur, running, cli, changes>>
Recheck ==
  /\ envCur /\ envCur' = FALSE /\ Bump /\ verified' = None
  /\ UNCHANGED <<ver, fid, link, pin, snap, running, cli, changes>>
CaptureDone ==
  /\ ~envCur /\ envCur' = TRUE /\ Bump
  /\ UNCHANGED <<ver, fid, link, pin, snap, verified, running, cli, changes>>
Admitted ==
  /\ (CheckPin => verified.f = pin)
  /\ (CheckLinkAtSpawn => Resolve(verified.f) = verified.t)
  /\ (CheckIdentityAtSpawn => verified.id = fid[verified.t])
  /\ (CheckSnapshotAtSpawn => Satisfies(verified.v, snap))
  /\ (CheckEnvAtSpawn => envCur)
Moved(e) == Resolve(e.f) /= e.t \/ e.id /= fid[e.t]
Spawn ==
  /\ running = NoRun /\ verified /= None
  /\ IF Admitted
       THEN /\ running' = [n |-> IF SpawnByName THEN verified.f ELSE verified.t,
                           t |-> Resolve(verified.f), v |-> ver[Resolve(verified.f)],
                           s |-> snap, env |-> envCur, pin |-> pin, id |-> verified.id]
            /\ UNCHANGED verified
       ELSE /\ Moved(verified) /\ verified' = None /\ UNCHANGED running
  /\ UNCHANGED <<ver, fid, link, pin, snap, envCur, probe, cli, changes>>
SessionNew ==
  /\ running /= NoRun /\ cli = NoCli
  /\ IF /\ (CheckLinkAtSession => Resolve(running.n) = running.t)
        /\ (CheckIdentityAtSession => fid[running.t] = running.id)
        /\ (CheckSnapshotAtSession => Satisfies(running.v, snap))
       THEN cli' = [v |-> ver[Resolve(running.n)], s |-> snap] /\ UNCHANGED <<running, verified>>
       ELSE running' = NoRun /\ verified' = None /\ UNCHANGED cli
  /\ UNCHANGED <<ver, fid, link, pin, snap, envCur, probe, changes>>
Exit ==
  /\ running /= NoRun /\ running' = NoRun /\ cli' = NoCli
  /\ UNCHANGED <<ver, fid, link, pin, snap, envCur, probe, verified, changes>>
Next == ProbeStart \/ ProbeFinish \/ FileChange \/ Retarget \/ Publish \/ SetPin
        \/ Recheck \/ CaptureDone \/ Spawn \/ SessionNew \/ Exit
Spec == Init /\ [][Next]_vars

TypeOK == ver \in [Files -> Versions] /\ snap \in 1..2 /\ pin \in Names /\ link \in {"A", "B"}
LaunchVerified == running /= NoRun => Satisfies(running.v, running.s)
LaunchRunsPinnedFile == running /= NoRun => running.n = running.pin
LaunchHasCapturedEnv == running /= NoRun => running.env
CliIsVerified == cli /= NoCli => cli.v = running.v
CliSatisfiesSnapshotAtExec == cli /= NoCli => Satisfies(cli.v, cli.s)
VerifiedIsCurrent == (verified /= None /\ verified.id = fid[verified.t])
                      => verified.v = ver[verified.t]
=============================================================================
