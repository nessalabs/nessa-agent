---
id: tooling-eval-world
title: Eval world
kind: statechart
status: proposed
sourceRevision: "ea562d80913bc3d4981702410a51a1bb339ea1e9"
summary: "An eval world starts its processes in dependency order, checks only a
  whole world, stops dependents first, kills a hung stop, sweeps processes that
  escaped, and fails the run on a start failure, an unplanned crash or a leak."
parent: tooling
sources:
  - docs/design/eval-suite.md
  - verification/eval/src/supervisor.ts
  - verification/eval/src/process.ts
diagramLinks: {}
model:
  spec: tla/services/tooling/EvalWorld.tla
  config: tla/services/tooling/EvalWorld.cfg
modelCheck:
  sourceRevision: "ea562d80913bc3d4981702410a51a1bb339ea1e9"
  checker: tlc-1.7.4
  date: 2026-12-08T00:08:09.498Z
  config: tla/services/tooling/EvalWorld.cfg
  modelDigest: 640c8e154ae412d077b1427ac3c2e6818a729fea5bd4bafcac94b0a323e2533c
  states: 453
  held:
    - TypeOK
    - NothingLeftRunning
    - StartFailureFails
    - CrashFails
    - StopsDependentsFirst
    - CheckOnlyOnAWholeWorld
    - LeakFails
    - NoDeadEnd
  broke: []
  unchecked: []
---
# Eval world

An eval world owns every process a check uses: the fake provider, the gateway,
the agent and the window. It starts them in dependency order, runs the check
only once all of them are up, and stops them dependents first. The run's
verdict comes from what the harness observes: exit statuses, processes it
finds after the stop, and whether the world could start at all. The contract
is in the [evaluation suite design](../../../design/eval-suite.md).

## One world

```mermaid
stateDiagram-v2
    [*] --> Starting
    Starting --> Starting: a process starts once what it needs is up
    Starting --> Ending: a process fails to start or dies / verdict fail
    Starting --> Checking: every process is up
    Checking --> Checking: a process is killed or crashes, and is restarted
    Checking --> Ending: the check ends / pass or fail
    Ending --> Ending: stop a process whose dependents are down; a hung stop is killed
    Ending --> Ending: sweep finds an escaped process / kill it, verdict fail
    Ending --> Done: nothing runs, nothing escaped / a crash makes the verdict fail
    Done --> [*]
```

A process exits either because the harness killed it or because it crashed.
The harness asks for a kill first (a pending kill), and still classifies the
exit by its exit status, never by whether a kill was pending, so a crash that
races a kill request still fails the run. A child can escape inside the
process group, which a group stop clears, or outside it with `setsid`, which
only the sweep by the world's environment tag finds.

## Rules the model checks

[`EvalWorld.tla`](../../tla/services/tooling/EvalWorld.tla) lets any process
fail to start, crash once, be killed, hang on stop, and leave a child inside
or outside its group, at any phase.

| Rule | Meaning |
|---|---|
| `StopsDependentsFirst` | A process is stopped only after everything that needs it is down. |
| `CheckOnlyOnAWholeWorld` | The check starts only when every process is up. |
| `NothingLeftRunning` | A finished world has no process running and nothing escaped, inside or outside the group. |
| `LeakFails` | Cleaning up an escaped process fails the run. |
| `CrashFails` | A finished world with an unplanned crash has the verdict fail. |
| `StartFailureFails` | A finished world in which some process never started has the verdict fail. |
| `NoDeadEnd` | Until the world is done, some step is always possible: a world never stops part way. |
| `AlwaysEnds` | Every world reaches done (deep run only, under the fairness in `Spec`). |

The first two and `LeakFails` are rules about one step. The model keeps the
names of the step rules a step broke in `slipped`, so the checker reports them
as invariants with a path. `slipped` stays empty in every correct behavior, so
it adds no states. `NoDeadEnd` is the part of `AlwaysEnds` that a bounded check
can see: a world stuck before done would stay there forever.

## Two checks

The page's own check runs through the state-docs checker, which stops at 2,000
distinct states and 20 seconds. It uses two processes (a provider `p` and a
gateway `g` that needs it), one kill request, and lets only the gateway leave
a child (`Escapers = {"g"}`). [`EvalWorld.cfg`](../../tla/services/tooling/EvalWorld.cfg)
finishes at 453 distinct states and holds every rule but `AlwaysEnds`, which
the checker cannot report broken.

The deep run uses the full world from the plan: four processes (provider,
gateway, agent and window; the agent and the window need the gateway), two kill
requests, one crash, and every process may leave a child. It holds every rule,
`AlwaysEnds` included, at 367,706 distinct states, depth 23, with no error, in
43 seconds on two workers (TLC 1.7.4). From `docs/state/tla/services/tooling`:

```sh
java -XX:+UseParallelGC -cp tla2tools.jar tlc2.TLC -workers 2 -config EvalWorldDeep.cfg EvalWorld.tla
```

## Controls

Each control weakens one guard in the model. All eleven break the rule named
under the page's own bounded check.

| Control | Breaks |
|---|---|
| Stop ignores dependents | `StopsDependentsFirst` |
| A check starts on a partial world | `CheckOnlyOnAWholeWorld` |
| Finish leaves a process running | `NothingLeftRunning` |
| A start failure passes | `StartFailureFails` |
| Stop does not kill the process group | `NothingLeftRunning` |
| A death during start is not noticed (the step and its fairness removed) | `NoDeadEnd` |
| A hung stop is never killed | `NoDeadEnd` |
| Nothing looks for processes outside the group (the sweep and its fairness removed) | `NothingLeftRunning` |
| A leaked process is cleaned up but the run still passes | `LeakFails` |
| An unplanned crash passes | `CrashFails` |
| A pending kill is enough to call an exit planned | `CrashFails` |

The controls are in
[`scripts/state-docs/probes/eval-world.mjs`](../../../../scripts/state-docs/probes/eval-world.mjs).
A control that removes a step also removes that step's fairness condition;
otherwise a liveness rule would pass for the wrong reason.

## Model coverage

Direct model: one world's start, check, stop, sweep and verdict, with start
failures, kills, one crash, hung stops and escaped children at every phase.

Excluded: what each process does inside the check, timing of the stop grace
and the kill wait, and restarts during the check beyond the dependency guard.
The supervisor in `verification/eval/src/supervisor.ts` is the first
implementation of this design; this page checks the design, not that code.
