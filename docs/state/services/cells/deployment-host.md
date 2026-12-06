---
id: cells-deployment-host
title: "Hold one runtime for each deployment a cell serves"
kind: statechart
status: proposed
parent: cells
summary: "The cell host keeps one slot per deployment. It starts a runtime only
  on a row it read as Serving, tells it to stop when the row leaves Serving, and
  frees the slot only when nothing of the old runtime is left."
sources:
  - docs/state/tla/services/cells/DeploymentHost.tla
  - crates/nessa-gateway/src/cell/slot.rs
  - crates/nessa-gateway/src/cell/host.rs
  - docs/design/logical-gateway/enterprise-contracts.md
  - design/features/gateway/cell-host.md
diagramLinks: {}
model:
  spec: tla/services/cells/DeploymentHost.tla
  config: tla/services/cells/DeploymentHost.cfg
  steps:
    Put: "The control plane writes the tenancy row."
    Observe: "The host reads the row, on a wake or on its poll."
    Admit: "A request asks for the deployment's runtime; the host reads the row
      first."
    Started: "A factory start comes back with a runtime."
    StartFailed: "A factory start fails; nothing was made."
    Stopped: "A runtime that was told to stop has let go of its stores."
    Work: "A request that holds a runtime does a piece of work on it."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-06T11:29:25.418Z
  config: tla/services/cells/DeploymentHost.cfg
  modelDigest: b44bcb6eacf3d5eac2d00baa61d8622a3bb6d2675a654994a4490dc6852e97ae
  states: 203
  held:
    - TypeOK
    - OneRuntime
    - HandedOnlyWhenServing
    - ClosedOnceKnown
    - NoWorkOnClosing
    - SlotMatches
    - Witness
  broke: []
  unchecked: []
---
# Hold one runtime for each deployment a cell serves

A cell process serves many deployments. For each one the host
(`DeploymentHost`) keeps a slot that says what exists for it in this process.
The [tenancy row](tenancy-row.md) is the only thing that says the cell serves
the deployment; the slot only follows it.

```mermaid
stateDiagram-v2
 [*] --> Idle
 Idle --> Starting: admit, row read as Serving
 Starting --> Running: start came back
 Starting --> Idle: start failed
 Starting --> Closing: row left Serving
 Running --> Closing: row left Serving
 Closing --> Idle: start came back or failed, and the runtime let go of its stores
```

- **Idle.** Nothing of the deployment exists in this process.
- **Starting.** One factory start is in flight. Other requests for the
  deployment wait for it; none starts a second one.
- **Running.** One runtime holds the deployment's stores. A request is handed
  it only in an admit that read the row as Serving.
- **Closing.** The runtime was told to stop, or a start that is no longer
  wanted has not come back yet. The slot stays taken until the start has come
  back and the runtime has let go of its stores, so a deployment that is
  resumed never has two runtimes on its stores.

Each start has a generation. A result is applied only to the slot that still
names its generation, so a late result cannot replace a newer state.

A request that holds a runtime checks the runtime's closing flag before each
piece of work. That is what stops work that was admitted just before the row
changed.

## What the model shows

- **Reading the row in admit is not enough by itself.** The row can change
  after a runtime is running, so the host also tells the runtime to stop when
  it reads a row that is not Serving, and requests check the closing flag.
- **A start that comes back needs no read of its own.** If the host saw the
  row leave Serving while the factory was starting, the slot is already
  Closing and the runtime is stopped at once. If the host has not seen it
  yet, the next admit or observe reads the row before anything is handed out.
- **The slot may not be freed early.** If it is freed when the runtime is
  told to stop, or while an unwanted start is in flight, a resume starts a
  second runtime beside the first.

## Bounded rule model

One deployment, two generations, three writes to the row. The control plane
writes at any time; reads, admits, start results, stops and request work
interleave in any order. The model does not cover the store failing a read
(the host refuses the request and changes nothing), the order of several
deployments (each slot is independent), or what a runtime does while it
stops.

In the model a read of the row and the change to the slot are one step. In
the code the read comes back first and is applied afterwards, so two reads
can be applied out of order. The host applies a read only if its revision is
not below the last one applied to that slot; that rule is outside the model
and has its own tests (`spec_cellhost_003`).

## Model coverage

Disposition: direct model. The bounded rule model section names the modeled
owner slice and finite abstraction.

Excluded: all exclusions stated in the Bounded rule model section remain
outside verification.

The slot's transitions are one pure function, `step`, in
`crates/nessa-gateway/src/cell/slot.rs`. A test walks every event from every
reachable slot and checks the model's rules on it; the host's tests run the
same sequences through the async shell with a fake factory. The plan and its
rules are in `design/features/gateway/cell-host.md`.

## Negative controls and witnesses

| Probe | Expected to break |
| --- | --- |
| Admit hands out a running runtime without reading the row | `HandedOnlyWhenServing` |
| The host sees the row leave Serving and leaves the runtime open | `ClosedOnceKnown` |
| The slot is free as soon as the runtime is told to stop | `OneRuntime` |
| The slot is free while an unwanted start is still in flight | `OneRuntime` |
| A request works on a runtime that was told to stop | `NoWorkOnClosing` |
| Witness: a second runtime runs after the first was stopped | `Witness` |
| Witness: a start comes back unwanted and its runtime is stopped at once | `Witness` |
| Witness: a start fails | `Witness` |
| Witness: a request is handed a runtime | `Witness` |
