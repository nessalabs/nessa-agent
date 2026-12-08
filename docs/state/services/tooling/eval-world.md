---
id: tooling-eval-world
title: Eval world
kind: statechart
status: proposed
sourceRevision: "2c0c74505baa006e1196c8d4ec0ab913c89a7839"
summary: "An eval world starts its processes in dependency order, checks only a
  whole world, stops dependents first, kills a hung stop, sweeps processes that
  escaped, and fails the run on a start failure, an unplanned crash or a leak."
parent: tooling
sources:
  - docs/design/eval-suite.md
  - verification/eval/src/supervisor.ts
  - verification/eval/src/process.ts
  - verification/eval/src/world.ts
  - verification/eval/src/gateway.ts
  - verification/eval/src/window.ts
  - verification/eval/src/agents.ts
diagramLinks: {}
model:
  spec: tla/services/tooling/EvalWorld.tla
  config: tla/services/tooling/EvalWorld.cfg
modelCheck:
  sourceRevision: "2c0c74505baa006e1196c8d4ec0ab913c89a7839"
  checker: tlc-1.7.4
  date: 2026-12-08T05:11:10.694Z
  config: tla/services/tooling/EvalWorld.cfg
  modelDigest: 7ad28e3bd93e3018ee2a3a7b66e0e6fb928e8fd3c4b1f7905fcbafde468b73b7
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
only the sweep finds.

The sweep finds a process by either of two marks. The first is the world's
environment tag, `NESSA_EVAL_WORLD`, which every process the world starts
inherits. The gateway starts agents and MCP servers with an empty environment
in process groups of their own, so the tag does not reach them. The second
mark covers them: every world has one temporary root directory, and the
control directory and the gateway's home, data and workspace sit under it. A
live process whose command line or working directory (on macOS, its
arguments and environment as `ps` shows them) names a path under that root is
the world's too. A process found either way after the stop fails the run.

A window's browser is one more process the world starts: a Playwright
browser server per engine, which needs the gateway and so stops before it.
The browser it launches runs in a process group of its own, so only the
server's clean close or the sweep ends it; that is why faults never pick the
window browser. A one-shot gateway command (`world.server.run`) carries the
tag too, is killed with its group when its timeout fires or the world begins
to stop, and is refused once the stop has begun.

Mock agents are not processes the world starts: the gateway starts and ends
them, each with a control folder under the world's root in its arguments,
so the sweep finds any the gateway leaves behind.

Some processes outlive their parent on purpose. The gateway keeps its
terminal helper running across a server restart (a Shepherd kept process,
[ADR 1671](../../../adr/done/1671-supervised-terminal-helper.md)), and records it under its own directory in a `kept` folder. A
restart leaves it for the next server to adopt. When the world stops the
gateway for good, it reads those records and ends the recorded processes
that are still under the world's root, gracefully and then hard, before the
sweep. Anything else that escaped is still a leak.

**Assumption.** Every process the world starts, and every process those
start, either inherits the tag or keeps a path under the world's root in its
command line or working directory. A process with neither is outside the
sweep's reach: it is a leak the run does not notice. The model names the
processes whose escaped children the sweep can see as `Seen`.

## Rules the model checks

[`EvalWorld.tla`](../../tla/services/tooling/EvalWorld.tla) lets any process
fail to start, crash once, be killed, hang on stop, and leave a child inside
or outside its group, at any phase. The sweep clears only the escaped
children of processes in `Seen`, and the world finishes once none of those is
left.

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
a child (`Escapers = {"g"}`), which the sweep can see (`Seen = {"g"}`). [`EvalWorld.cfg`](../../tla/services/tooling/EvalWorld.cfg)
finishes at 453 distinct states and holds every rule but `AlwaysEnds`, which
the checker cannot report broken.

The deep run uses the full world from the plan: four processes (provider,
gateway, agent and window; the agent and the window need the gateway), two kill
requests, one crash, and every process may leave a child the sweep can see.
It holds every rule,
`AlwaysEnds` included, at 367,706 distinct states, depth 23, with no error, in
43 seconds on two workers (TLC 1.7.4). From `docs/state/tla/services/tooling`:

```sh
java -XX:+UseParallelGC -cp tla2tools.jar tlc2.TLC -workers 2 -config EvalWorldDeep.cfg EvalWorld.tla
```

## Controls

Each control weakens one guard in the model. All twelve break the rule named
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
| A child outside the sweep's reach is a leak that goes unnoticed (the gateway's escaped child is not in `Seen`) | `NothingLeftRunning` |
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

Excluded: how a process is matched to the world (the tag or the root; the
model takes `Seen` as given), what each process does inside the check, timing of the stop grace
and the kill wait, and restarts during the check beyond the dependency guard.
The supervisor in `verification/eval/src/supervisor.ts` is the first
implementation of this design; this page checks the design, not that code.
