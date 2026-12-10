--------------------------- MODULE HostRuntimeHandshake ---------------------------
\* One direct agent process (OpenCode, Kiro, Antigravity) from admission to
\* its first turn. A "host" launch runs the program HostRuntimes resolved: the
\* gateway verified its version, and admission at spawn checked that version
\* against the snapshot current then. An "unverified" launch runs a program
\* nothing probed (the agent's mock, or an explicit command in the gateway's
\* configuration): admission reads the band of the snapshot current then and
\* has no version. The file can be replaced between admission and exec, so the
\* process reports the version of the file it actually started. At
\* `initialize` the admission's own check decides: a host launch must report
\* exactly the verified version; an unverified one must fit the band it was
\* admitted under. A version above an unenforced max-tested runs, and the
\* turn's execution audit records it before the first turn. A publish after
\* the spawn applies to the next spawn (contracts N4), so the band a process is
\* held to is the one it was admitted under.
EXTENDS Naturals
CONSTANTS MaxChanges
Versions == 1..4
Kinds == {"host", "unverified"}
MaxTested == 3
Min(s) == 2
Blocked(s) == IF s = 1 THEN {} ELSE {3}
Fit(v, s, enforce) ==
  IF v \in Blocked(s) THEN "Blocked"
  ELSE IF v < Min(s) THEN "Below"
  ELSE IF v > MaxTested THEN (IF enforce THEN "AboveEnforced" ELSE "AboveTested")
  ELSE "InBand"
Runs(v, s, enforce) == Fit(v, s, enforce) \in {"InBand", "AboveTested"}

CheckReportedIsVerified == TRUE
CheckUnverifiedBand == TRUE
AuditAboveTested == TRUE

VARIABLES fileV, enforce, snap, verified, kind, phase, admittedV, admittedAt,
          reported, audited, changes
vars == <<fileV, enforce, snap, verified, kind, phase, admittedV, admittedAt,
          reported, audited, changes>>
None == 0

Init ==
  /\ fileV \in Versions /\ enforce \in BOOLEAN /\ snap = 1
  /\ verified = None /\ kind \in Kinds /\ phase = "idle"
  /\ admittedV = None /\ admittedAt = 0 /\ reported = None /\ audited = FALSE
  /\ changes = 0

Probe ==
  /\ kind = "host" /\ phase = "idle" /\ verified' = fileV
  /\ UNCHANGED <<fileV, enforce, snap, kind, phase, admittedV, admittedAt,
                 reported, audited, changes>>
FileChange ==
  /\ changes < MaxChanges /\ fileV' \in Versions \ {fileV}
  /\ changes' = changes + 1
  /\ verified' = IF phase = "idle" THEN None ELSE verified
  /\ UNCHANGED <<enforce, snap, kind, phase, admittedV, admittedAt, reported, audited>>
Publish ==
  /\ snap = 1 /\ snap' = 2
  /\ verified' = IF phase = "idle" THEN None ELSE verified
  /\ UNCHANGED <<fileV, enforce, kind, phase, admittedV, admittedAt, reported,
                 audited, changes>>
Admit ==
  /\ phase = "idle"
  /\ IF kind = "host"
       THEN /\ verified /= None /\ verified = fileV /\ Runs(verified, snap, enforce)
            /\ admittedV' = verified
       ELSE admittedV' = None
  /\ admittedAt' = snap /\ phase' = "admitted"
  /\ UNCHANGED <<fileV, enforce, snap, verified, kind, reported, audited, changes>>
Exec ==
  /\ phase = "admitted" /\ phase' = "started" /\ reported' = fileV
  /\ UNCHANGED <<fileV, enforce, snap, verified, kind, admittedV, admittedAt,
                 audited, changes>>
Accepted ==
  IF kind = "host"
    THEN (CheckReportedIsVerified => reported = admittedV)
    ELSE (CheckUnverifiedBand => Runs(reported, admittedAt, enforce))
Handshake ==
  /\ phase = "started"
  /\ IF Accepted
       THEN /\ phase' = "ready"
            /\ audited' = (AuditAboveTested
                            /\ Fit(reported, admittedAt, enforce) = "AboveTested")
       ELSE /\ phase' = "refused" /\ UNCHANGED audited
  /\ UNCHANGED <<fileV, enforce, snap, verified, kind, admittedV, admittedAt,
                 reported, changes>>
Exit ==
  /\ phase \in {"ready", "refused"} /\ phase' = "idle"
  /\ admittedV' = None /\ admittedAt' = 0 /\ reported' = None /\ audited' = FALSE
  /\ verified' = None
  /\ UNCHANGED <<fileV, enforce, snap, kind, changes>>
Next == Probe \/ FileChange \/ Publish \/ Admit \/ Exec \/ Handshake \/ Exit
Spec == Init /\ [][Next]_vars

TypeOK == fileV \in Versions /\ snap \in 1..2 /\ kind \in Kinds
  /\ phase \in {"idle", "admitted", "started", "ready", "refused"}
ReadyRunsVerifiedFile == (phase = "ready" /\ kind = "host") => reported = admittedV
ReadyFitsAdmittedBand == phase = "ready" => Runs(reported, admittedAt, enforce)
AboveTestedIsAudited ==
  (phase = "ready" /\ Fit(reported, admittedAt, enforce) = "AboveTested") => audited
AuditedOnlyAboveTested ==
  audited => (phase = "ready" /\ Fit(reported, admittedAt, enforce) = "AboveTested")
=============================================================================
