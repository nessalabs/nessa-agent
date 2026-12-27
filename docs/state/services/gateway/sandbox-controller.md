---
id: gateway-sandbox-controller
title: "Reset and destroy a team chat's sandbox without bringing old work back"
kind: statechart
status: proposed
parent: gateway
summary: "The leader's sandbox controller beyond wake and sleep: a reset writes
  the record asleep with no snapshot and closes the generation's runner; a
  snapshot answer commits only at the revision it was asked at; the hub accepts
  and runs only on the record's key; a destroyed sandbox keeps its record as a
  tombstone, so a late wake request never asks the provider for a key it
  destroyed."
sources:
  - docs/state/tla/services/gateway/SandboxController.tla
  - crates/nessa-sandbox/src/domain/lifecycle.rs
  - crates/nessa-sandbox/src/application/controller.rs
  - crates/nessa-sandbox-host/src/sandbox_runner/hub.rs
  - crates/nessa-sandbox/src/application/metering.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/SandboxController.tla
  config: tla/services/gateway/SandboxController.cfg
  steps:
    Wake: "The leader records the next generation waking and asks the provider to
      create it; a deleted chat's late wake request lands here too."
    Start: "A create ask lands: the instance comes up from the committed snapshot."
    Hello: "A runner dials; the hub accepts only the record's key while waking or
      awake, of the leader's incarnation."
    WakeTimeout: "The wake times out before a hello; the record sleeps again."
    Run: "A turn runs on an accepted connection and writes its work."
    AskSnapshot: "Idle: the leader asks the serving runner for a snapshot at the
      revision it read."
    Drop: "The serving runner's connection drops; its instance keeps running."
    LostRunner: "The runner is gone past the budget: the sweep asks the provider for
      a snapshot of the instance's disk."
    LostAtRest: "Only without the defence: the sweep reads a stopped instance at
      rest and puts the record to sleep with its older snapshot."
    Answer: "The snapshot answer arrives, possibly after a reset; it commits
      'stopping' with the snapshot, or is dropped."
    Settle: "The provider reads the stopped generation at rest; the record sleeps."
    Sweep: "The leader stops a running instance that is not the record's serving key."
    Reset: "A person resets: the record sleeps with no snapshot, and the
      generation's connection is closed."
    Destroy: "The chat is deleted: every key of the sandbox is destroyed."
    Restore: "A point-in-time restore copies the record back under a new incarnation."
    RollForward: "The leader rewrites a record of another incarnation asleep under its own."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-06T13:38:38.119Z
  config: tla/services/gateway/SandboxController.cfg
  modelDigest: de4b377883530046aeebe3abd54e87a045301aa0c12af5ce97df0373798671db
  states: 841
  held:
    - TypeOK
    - ResetForgets
    - CommittedWorkKept
    - NoRetiredKeyAsked
    - NoWakeAfterDelete
    - Witness
  broke: []
  unchecked: []
---
# Reset and destroy a team chat's sandbox without bringing old work back

[SandboxLifecycle](sandbox-lifecycle.md) checks wake, sleep and a leader
change. This model checks the controller's other decisions on the leader
(P2-6 thread 6c): a person resets the sandbox, the chat is deleted and its
sandbox destroyed, and a restore copies back a record written under an older
store incarnation (that scenario is on
[sandbox-controller-restore.md](sandbox-controller-restore.md), a copy of the
same spec with its own state budget).

```mermaid
stateDiagram-v2
    [*] --> Absent
    Absent --> Waking: wake / record gen 1, ask create
    Asleep --> Waking: wake / record gen+1, ask create
    Waking --> Awake: hello of the record's key
    Waking --> Asleep: wake timeout
    Awake --> Stopping: snapshot answer at the asked revision
    Stopping --> Asleep: provider reads gen at rest
    Asleep --> Asleep: reset / snapshot dropped
    Waking --> Asleep: reset / connection closed, instance destroyed
    Awake --> Asleep: reset / connection closed, instance destroyed
    Asleep --> Destroying: chat deleted / every key destroyed
    Awake --> Destroying: chat deleted / every key destroyed
    Destroying --> Destroying: late wake refused
```

## Rules

| Rule | What it means |
| --- | --- |
| `ResetForgets` | After a reset, no run starts on a disk that holds work the reset discarded, and no snapshot committed after it holds that work. |
| `CommittedWorkKept` | Every run starts on a disk, and every committed snapshot holds, every turn's work since the last reset. |
| `NoRetiredKeyAsked` | No wake asks the provider for a key it destroyed. |
| `NoWakeAfterDelete` | Nothing wakes a deleted chat's sandbox. |

## Adversary actions

Each row is an action of the model that the design text gives an adversary
or a fault, the defence that stops it, and the negative control that removes
that defence and must break the named rule.
`scripts/state-docs/adversary-actions.test.mjs` checks that each action and
defence is in the model and that the control removes the defence.

The restore adversary action is on [sandbox-controller-restore.md](sandbox-controller-restore.md), and the lost runner's on [sandbox-controller-lost.md](sandbox-controller-lost.md). Where only a connected runner can make a snapshot, a lost runner's generation is given up: [sandbox-controller-forfeit.md](sandbox-controller-forfeit.md).

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Answer`: a snapshot answer asked for before a reset arrives after it | `SnapshotAtRevision` | Commit a snapshot answer whenever the record is awake, whatever revision it was asked at | `ResetForgets` |
| `Hello`: the reset generation's runner dials again after the next wake | `AcceptOnlyRecordKey` | Accept a hello from any running instance and run on any accepted connection | `CommittedWorkKept` |
| `Wake`: a wake request still in flight reaches a deleted chat | `TombstoneOnDestroy` | Remove a destroyed sandbox's record, so a late wake starts again at generation 1 | `NoRetiredKeyAsked`, `NoWakeAfterDelete` |

## Negative controls and witnesses

Probes in `scripts/state-docs/probes/sandbox-controller.mjs`. Each narrows
`ControlScope` to its scenario.

| Probe | Expected to break |
| --- | --- |
| Commit a snapshot answer whenever the record is awake, whatever revision it was asked at | `ResetForgets` |
| Accept a hello from any running instance and run on any accepted connection | `CommittedWorkKept` |
| Remove a destroyed sandbox's record, so a late wake starts again at generation 1 | `NoRetiredKeyAsked`, `NoWakeAfterDelete` |
| Witness: a turn after a reset runs on a fresh disk | `Witness` |
| Witness: a sleep commits a snapshot | `Witness` |
| Witness: the reset generation's instance is still up after the reset | `Witness` |

## What the model leaves out

Leader changes and late provider stops are on
[sandbox-lifecycle.md](sandbox-lifecycle.md); here every provider effect
lands at once except a create. A reset deletes the old snapshot after its
record write commits; a leader that dies between the two leaves the snapshot
behind, which costs storage and never brings its work back (the record no
longer names it).

## Measures

Wakes, lost wakes, awake time, snapshot sizes and swept instances are read
off the record writes this page describes, as the audit records them
(`MeteredAudit` in `metering.rs`), and the provider's start and snapshot
calls are timed around the port (`MeteredProvider`). The controller keeps no
state for them, and a write the audit refuses is not measured. The names and
the numbers measured with them are on
[What a team chat's sandbox costs](../../../design/logical-gateway/sandbox-costs.md).
