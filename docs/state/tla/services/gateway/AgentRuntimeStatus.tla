------------------------- MODULE AgentRuntimeStatus -------------------------
\* The one published runtime status of one agent and its per-agent
\* generation (contract C7). Inputs: a login-shell capture that lands
\* (the PATH copy "A" replaces the fallback copy "F"), a catalog snapshot
\* publish (SnapshotId 1 -> 2 raises the minimum), a pin to copy "B"
\* (agents.setExecutablePath), a file replaced on disk that nothing notices,
\* and the two ways it is noticed: a Re-check (agents.recheckRuntimes) or an
\* external re-probe (a spawn whose identity check failed). HostRuntimes is
\* the only writer. Every input bumps the generation; a probe reads the
\* inputs of its generation and its result is published only if no newer
\* generation began while it ran. Live updates (agents.updateRuntime) are
\* deferred (C8) and are not inputs here. A gateway restart starts a new
\* process with a new gatewayEpoch and generations from 0 again; one window
\* (the client) holds the last status it accepted and orders answers by
\* (gatewayEpoch, generation), resetting on a new epoch (contracts N5).
EXTENDS Naturals, FiniteSets

GenCheck == TRUE        \* FALSE: a probe result is published even when its inputs moved while it ran
Invalidates == TRUE     \* FALSE: setExecutablePath stores the pin without starting a new generation
CaptureBumps == TRUE    \* FALSE: a landed capture changes the PATH copy without a new generation
PublishBumps == TRUE    \* FALSE: a snapshot publish does not start a new generation
RecheckBumps == TRUE    \* FALSE: Re-check answers from the cached status
EpochReset == TRUE      \* FALSE: a client keeps its generation high-water mark across a new gatewayEpoch

Copies == {"F", "A", "B"}
Values == {"ready", "outdated"}
MinVer(s) == s
Compute(v, s) == IF v >= MinVer(s) THEN "ready" ELSE "outdated"

VARIABLES found, pinned, snap, ver, unseen, gen, dirty, probes, pub, inputs,
          epoch, cEpoch, cGen, cPub
vars == <<found, pinned, snap, ver, unseen, gen, dirty, probes, pub, inputs,
          epoch, cEpoch, cGen, cPub>>
client == <<cEpoch, cGen, cPub>>

Active == IF pinned THEN "B" ELSE found
Status == Compute(ver[Active], snap)

Init ==
  /\ found = "F" /\ pinned = FALSE /\ snap = 1
  /\ ver = [c \in Copies |-> IF c = "F" THEN 0 ELSE IF c = "A" THEN 1 ELSE 2]
  /\ unseen = FALSE
  /\ gen = 0 /\ dirty = TRUE /\ probes = {} /\ pub = "outdated" /\ inputs = 0
  /\ epoch = 1
  /\ cEpoch = 1 /\ cGen = 0 /\ cPub = "outdated"

ControlScope == Cardinality(probes) <= 2 /\ inputs <= 3 /\ epoch <= 2

Bump(on) == IF on THEN gen' = gen + 1 /\ dirty' = TRUE ELSE UNCHANGED <<gen, dirty>>

CaptureLands ==
  /\ found = "F" /\ found' = "A" /\ Bump(CaptureBumps) /\ inputs' = inputs + 1
  /\ UNCHANGED <<pinned, snap, ver, unseen, probes, pub, epoch, cEpoch, cGen, cPub>>
Publish ==
  /\ snap = 1 /\ snap' = 2 /\ Bump(PublishBumps) /\ inputs' = inputs + 1
  /\ UNCHANGED <<found, pinned, ver, unseen, probes, pub, epoch, cEpoch, cGen, cPub>>
SetPin ==
  /\ ~pinned /\ pinned' = TRUE /\ Bump(Invalidates) /\ inputs' = inputs + 1
  /\ UNCHANGED <<found, snap, ver, unseen, probes, pub, epoch, cEpoch, cGen, cPub>>
FileReplaced ==
  /\ ver[found] < 2 /\ ver' = [ver EXCEPT ![found] = 2] /\ unseen' = TRUE /\ inputs' = inputs + 1
  /\ UNCHANGED <<found, pinned, snap, gen, dirty, probes, pub, epoch, cEpoch, cGen, cPub>>
Recheck ==
  /\ unseen' = FALSE /\ Bump(RecheckBumps) /\ inputs' = inputs + 1
  /\ UNCHANGED <<found, pinned, snap, ver, probes, pub, epoch, cEpoch, cGen, cPub>>
ExternalReprobe ==
  /\ unseen /\ unseen' = FALSE /\ Bump(TRUE) /\ inputs' = inputs + 1
  /\ UNCHANGED <<found, pinned, snap, ver, probes, pub, epoch, cEpoch, cGen, cPub>>
ProbeStart ==
  /\ dirty /\ dirty' = FALSE
  /\ probes' = probes \cup {<<Status, gen>>}
  /\ UNCHANGED <<found, pinned, snap, ver, unseen, gen, pub, inputs, epoch, cEpoch, cGen, cPub>>
Accepts(e, g) == IF EpochReset /\ e # cEpoch THEN TRUE ELSE g >= cGen
Deliver(e, g, p) ==
  IF Accepts(e, g) THEN cEpoch' = e /\ cGen' = g /\ cPub' = p ELSE UNCHANGED client
ProbeEnd(r) ==
  /\ r \in probes /\ probes' = probes \ {r}
  /\ IF ~GenCheck \/ r[2] = gen
       THEN pub' = r[1] /\ Deliver(epoch, r[2], r[1])
       ELSE UNCHANGED <<pub, cEpoch, cGen, cPub>>
  /\ UNCHANGED <<found, pinned, snap, ver, unseen, gen, dirty, inputs, epoch>>
Restart ==
  /\ epoch = 1 /\ epoch' = 2 /\ probes = {}
  /\ found' = "F" /\ unseen' = FALSE
  /\ gen' = 0 /\ dirty' = TRUE /\ pub' = "outdated" /\ inputs' = inputs + 1
  /\ Deliver(2, 0, "outdated")
  /\ UNCHANGED <<pinned, snap, ver, probes>>

Next ==
  \/ CaptureLands \/ Publish \/ SetPin \/ FileReplaced \/ Recheck \/ ExternalReprobe
  \/ ProbeStart \/ \E r \in probes : ProbeEnd(r)
  \/ Restart
Spec == Init /\ [][Next]_vars

TypeOK == pub \in Values /\ snap \in 1..2 /\ found \in Copies
StatusCurrent == (~unseen /\ ~dirty /\ probes = {}) => pub = Status
ClientCurrent == (~unseen /\ ~dirty /\ probes = {}) => cPub = pub
Witness == TRUE
=============================================================================
