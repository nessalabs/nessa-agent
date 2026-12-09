---
id: tooling-eval-cells
title: Eval cells
kind: statechart
status: proposed
sourceRevision: "25bedb206c990ec76425d7961eeb1e37c76e055e"
summary: "A cell world provisions per-deployment directories and credentials,
  starts nessa cell serve, manages tenancy rows and forked tenant gateways, and
  stops the cell and all forked gateways on teardown."
parent: tooling
sources:
  - docs/design/eval-suite.md
  - verification/eval/src/cells.ts
  - verification/eval/src/world.ts
diagramLinks: {}
model:
  spec: tla/services/tooling/EvalCells.tla
  config: tla/services/tooling/EvalCells.cfg
---
# Eval cells

A cell world (`gateway.cells()`) runs `nessa cell serve` with isolated
per-deployment directories and credentials, exposing `cell.tenancy` records
alongside `gateway.health`. The process supervisor lifetime stays on
[Eval world](eval-world.md); this page owns the cell server, tenancy rows, and
forked tenant gateway lifecycle.

## Lifecycle

```mermaid
stateDiagram-v2
    [*] --> Preparing
    Preparing --> Starting: deployments provisioned
    Preparing --> Ending: prepare fails / could not start
    Starting --> Checking: cell serve healthy
    Starting --> Ending: cell fails to start / could not start
    Checking --> Checking: put tenancy row (serving, suspended, or gone)
    Checking --> Checking: spawn tenant gateway for serving row
    Checking --> Checking: restart cell / tenant gateways stop
    Checking --> Ending: check ends
    Ending --> Ending: stop cell and forked tenant gateways
    Ending --> Done: nothing left up
    Done --> [*]
```

## Rules the model checks

[`EvalCells.tla`](../../tla/services/tooling/EvalCells.tla) checks:

| Rule | Meaning |
|---|---|
| `GatewaysNeedCell` | No forked tenant gateway remains running without the cell server. |
| `CheckOnlyWhenCellUp` | The check starts only once `cell serve` is up. |
| `SpawnRequiresServingTenancy` | A tenant gateway spawns only for a deployment with a `serving` tenancy row. |
| `NothingLeftUpAtDone` | A finished world leaves neither the cell nor any tenant gateway running. |
| `NoDeadEnd` | Until `done`, a next step is always enabled. |
| `AlwaysEnds` | Every cell world reaches `done` (deep config). |

## Controls

Each negative control in
[`scripts/state-docs/probes/eval-cells.mjs`](../../../../scripts/state-docs/probes/eval-cells.mjs)
weakens one guard in `EvalCells.tla` and verifies that TLC reports the named
invariant violated.

## Model coverage

Direct model: cell preparation, `cell serve` startup and restart, tenancy row
updates, forked tenant gateway spawning, and teardown.

Excluded: OS process group killing and sweeping ([Eval world](eval-world.md))
and the product's internal cell routing ([Cell routing](../cells/cell-routing.md)).
