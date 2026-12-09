---
id: tooling-eval-pair
title: Eval pair
kind: statechart
status: proposed
sourceRevision: "c7dc68fb72d12b9d5e64bc9620ff02a55d516fcb"
summary: "A pair world starts two gateway replicas on one Postgres. One of them
  leads. Cutting a replica's link to the store drops its lead, and that
  replica's own stop is not a crash. A death during start is could not start. An
  unplanned crash fails the run."
parent: tooling
sources:
  - docs/design/eval-suite.md
  - verification/eval/src/pair.ts
  - verification/eval/src/store-link.ts
  - verification/eval/src/gateway-health.ts
  - verification/eval/src/supervisor.ts
  - verification/eval/src/world.ts
diagramLinks: {}
model:
  spec: tla/services/tooling/EvalPair.tla
  config: tla/services/tooling/EvalPair.cfg
modelCheck:
  sourceRevision: "c7dc68fb72d12b9d5e64bc9620ff02a55d516fcb"
  checker: tlc-1.7.4
  date: 2026-12-09T01:46:27.213Z
  config: tla/services/tooling/EvalPair.cfg
  modelDigest: 997e7a50ec8d8a6df79913da337fa573648de25eee69c4e45ab9818c52e0cfee
  states: 848
  held:
    - TypeOK
    - OneLeader
    - LeaderSeesTheStore
    - PartitionDropsTheLead
    - CheckOnlyOnAWholePair
    - StartDeathIsCouldNotStart
    - DeposedStopIsPlanned
    - PausedNeverLeads
    - NothingLeftPaused
    - UnplannedCrashFails
    - CouldNotStartIsNotACrash
    - NoDeadEnd
  broke: []
  unchecked: []
---
# Eval pair

A pair world is the eval world's two-replica setup. The world still owns
every process, stops dependents first, kills a hung stop, and sweeps what
escaped: that lifetime stays on the [Eval world](eval-world.md) page, because
each new process is a `ProcessSpec` with `needs`. This page owns the facts
that page does not: who leads, what a cut link does, and how a death during
start differs from a crash during the check.

Postgres itself is not one of those processes. It is the CI service behind
`NESSA_EVAL_POSTGRES_URL` or `NESSA_STRESS_POSTGRES_URL`. Each replica reaches
it through a store link the world starts, so a partition is killing that
link. The fake KMS is a process too: a shared deployment seals its secrets
with a key service, and the replicas do not start until it has printed its
endpoint. Auth init runs then, against that database, so the owner is in
the registry the replicas open.

## Who leads

```mermaid
stateDiagram-v2
    [*] --> Starting
    Starting --> Starting: a replica starts / standby
    Starting --> Starting: elect one leader
    Starting --> Ending: a replica dies / could not start
    Starting --> Checking: every replica is up and one leads
    Checking --> Checking: cut a link / that leader becomes standby
    Checking --> Checking: pause a replica / a leader becomes standby
    Checking --> Checking: resume a paused replica
    Checking --> Checking: a standby with an open link takes the lead
    Checking --> Checking: a cut or once-paused replica stops itself / planned
    Checking --> Checking: a replica dies on an open link / crash
    Checking --> Ending: the check ends
    Ending --> Ending: stop a replica that is still up
    Ending --> Done: nothing is up / a crash fails the run
    Done --> [*]
```

| Phase | Replicas | Links | Role | Verdict |
|---|---|---|---|---|
| Starting | each down, then up | open | standby, then one leader | none |
| Starting, a death | the dead replica is down | open | none for it | could not start, and the phase is ending |
| Checking | up at entry; a later stop takes one down | open until a cut | one leader, or none in the gap after a cut drops the lead | none until the check ends |
| Checking, a crash | the crashed replica is down and its link is still open | open | none for it | the finished run fails |
| Checking, paused | the paused replica is up and stopped (SIGSTOP); `pair.replicas` still shows its last line, and the lease row moves on once its term lapses | unchanged | not leader | none |
| Checking, deposed | the cut, or once-paused and now resumed, replica stops itself | cut, or open after a pause | none for it | not a crash |
| Ending | stop whatever is still up | unchanged | none as each stops | the check's verdict, or fail when a crash happened |
| Done | none up | unchanged | none | pass, fail, or could not start |

A cut does not by itself kill the replica. The product stops a deposed leader
with exit 75 once it can no longer renew the lease. The replica's process
spec names 75, and the supervisor counts that exit as planned only after the
world has cut that replica's link or paused it, and only once the world is
checking. A paused replica cannot renew its lease, so another replica can take
the lead while it sleeps; once resumed it finds the lease gone and exits 75.
The world makes that true rather than hoping for it: `world.faults.resume`
refuses a paused lease holder until the deployment's lease row
(`deployment.lease`) has moved past the epoch it read at the pause, so a
leader's pause always ends after a takeover, as the model's `Pause` step
assumes. A paused standby held nothing and resumes freely. Stopping or
killing a paused holder does not ask that guard: the signal wakes it to end,
not to serve.
An exit 75 from a replica whose link is open and that was never paused fails
the run. Stopping or killing a paused replica sends SIGCONT right after the
signal, so it takes the signal itself instead of being escalated to SIGKILL. During start the same
code is "could not start", because the world never reached the check.

The pair does not enter the check when `/health` answers. A standby answers
ready too. The replicas start one after another, and the last one's ready
waits until the deployment's lease row is held and names the one replica
whose log says it is leading. Both are already
running during that wait. That is the checking entry on the chart above.

## Alternatives

Putting the replicas, the links and the crash into
[Eval world](eval-world.md) loses. That model is already 453 states with two
processes, and its deep run with four processes is 367,706. The page checker
stops at 2,000 states. Leadership is a different fact from the process
lifetime: a partition happens during the check, a hung stop happens while the
world is ending, and they share no state. This page stays well under that for
two replicas (848 with pauses). The deep run uses three replicas, 11,585
states, and also checks that every world finishes.

Cutting the store with iptables, or with a network namespace, loses. Both
need root, which the pull-request tier does not have, and a rule the world
installed is not a process the sweep can see. A store link is a process the
world already knows how to stop and to find afterwards.

One link in front of both replicas loses. Cutting it partitions every replica
from the store, so nobody can take the lead. One link per replica is what
makes "cut a replica off Postgres" a failover. A split between the replicas
themselves, so they cannot relay to each other, is a different fault. This
capability is the store link.

Treating every exit 75 as a crash loses. The gateway stops itself on purpose
when it loses the lease after its link is cut, with that code. Calling that
exit a crash would fail every run in which a partition worked. Naming the
code on the replica spec, and counting it only after the world cut that
replica's link, keeps every other exit a crash. An exit 75 while the link is
still open fails the run. The model records the difference: a death on an
open link sets `crashed`, and a stop after a cut adds the replica to
`deposed` and leaves `crashed` alone.

## Rules the model checks

[`EvalPair.tla`](../../tla/services/tooling/EvalPair.tla) has one phase for the
world and, per replica, whether it is up, whether its link is open, and
whether it leads, stands by, or has no role, whether it is paused, and two
sets: `stalled`, the replicas that were ever paused (what the product sees),
and `starved`, the replicas the harness took the lease from by a cut or a
pause (what the supervisor believes). Election, a cut, a pause, a resume,
taking the lead, a deposed stop and one crash are the checking-phase steps.
A deposed stop sets `crashed` when the replica is not in `starved`, so a
harness that forgot to mark a pause breaks `DeposedStopIsPlanned`. The
step-shaped rules are kept in `slipped`, as on the eval world page, so a
broken guard is an invariant with a path and `slipped` stays empty in a
correct behavior.

| Rule | Meaning |
|---|---|
| `OneLeader` | At most one replica leads. |
| `LeaderSeesTheStore` | A leader's link is open. |
| `PartitionDropsTheLead` | Cutting the leader's link leaves it not leading. |
| `CheckOnlyOnAWholePair` | The check starts only when every replica is up and one leads. |
| `StartDeathIsCouldNotStart` | A death while the world is starting ends it as could not start. |
| `DeposedStopIsPlanned` | A replica that stops itself after a cut or a pause does not count as a crash. |
| `PausedNeverLeads` | A paused replica never leads. |
| `NothingLeftPaused` | A finished world has no replica left paused. |
| `UnplannedCrashFails` | A finished world with an unplanned crash has the verdict fail. |
| `CouldNotStartIsNotACrash` | Could not start is not a crash, and the check never began. |
| `NoDeadEnd` | Until the world is done, some step is always possible. |
| `AlwaysEnds` | Every world reaches done (deep run only). |

## Two checks

The page's own check uses two replicas and finishes at 848 distinct states,
depth 15. It holds every rule but `AlwaysEnds`. The deep run uses three
replicas and holds every rule, `AlwaysEnds` included, at 11,585 distinct
states, depth 20, with no error. From `docs/state/tla/services/tooling`:

```sh
java -XX:+UseParallelGC -cp tla2tools.jar tlc2.TLC -workers 2 -config EvalPairDeep.cfg EvalPair.tla
```

## Controls

Each control weakens one guard. All eleven break the rule named under the
page's own check.

| Control | Breaks |
|---|---|
| A cut leader keeps the lead | `PartitionDropsTheLead`, `LeaderSeesTheStore` |
| Two replicas can lead | `OneLeader` |
| A check starts on one replica | `CheckOnlyOnAWholePair` |
| A death during start is a crash | `StartDeathIsCouldNotStart` |
| A deposed replica's stop is a crash | `DeposedStopIsPlanned` |
| An unplanned crash still passes | `UnplannedCrashFails` |
| A world that has stopped starting never finishes | `NoDeadEnd` |
| A paused replica is not starved of its lease | `DeposedStopIsPlanned` |
| A paused replica takes the lead | `PausedNeverLeads` |
| A world ends with a replica still paused | `NothingLeftPaused` |
| A paused leader keeps the lead | `PausedNeverLeads` |

The controls are in
[`scripts/state-docs/probes/eval-pair.mjs`](../../../../scripts/state-docs/probes/eval-pair.mjs).
The control that removes `Finish` also removes that step's fairness condition.

## Model coverage

Direct model: election, a cut of one replica's store link, a pause and
resume of one replica, the other replica taking the lead, a deposed stop, one unplanned crash, and a death during
start, then the stop and the verdict.

Excluded: the process lifetime (dependents, a hung stop, the sweep), which
the eval world model owns. A death during start is that model's `fail`; the
story reads the same report as could not start. This model has no exit codes.
A death on an open link is its unplanned crash. The supervisor applies that
same split to exit 75: the code is a planned stop only after the world has
cut that replica's link or paused it, and an exit 75 from a replica that was
neither fails the run. Also excluded: how a replica decides
it leads (the product's lease; the harness reads the deployment's lease row
and each replica's own log),
the lease TTL, and Postgres itself, which the world does not start.
The harness in `verification/eval/src/pair.ts` is the first implementation of
this design; this page checks the design, not that code.
