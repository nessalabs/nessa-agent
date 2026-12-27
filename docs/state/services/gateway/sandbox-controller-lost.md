---
id: gateway-sandbox-controller-lost
title: "A lost runner's sandbox sleeps with all its work"
kind: statechart
status: proposed
parent: gateway
summary: "The sandbox-controller model in its lost-runner scope: the serving
  runner's connection drops while its instance runs, the sweep asks the provider
  for a snapshot of the disk, and the same runner may dial again and run turns
  before that answer lands. The answer commits only at the revision it was asked
  at, and every accepted hello writes the record, so a snapshot taken before a
  re-dial never replaces the work done after it."
sources:
  - docs/state/tla/services/gateway/SandboxControllerLost.tla
  - crates/nessa-sandbox/src/domain/lifecycle.rs
  - crates/nessa-sandbox/src/application/controller.rs
  - crates/nessa-sandbox-host/src/sandbox_runner/hub.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/SandboxControllerLost.tla
  config: tla/services/gateway/SandboxControllerLost.cfg
  steps:
    Wake: "The leader records the next generation waking and asks the provider to
      create it."
    Start: "A create ask lands: the instance comes up from the committed snapshot."
    Hello: "A runner dials; the hub accepts only the record's key, of the leader's
      incarnation."
    WakeTimeout: "The wake times out before a hello; the record sleeps again."
    Run: "A turn runs on an accepted connection and writes its work."
    AskSnapshot: "Idle: the leader asks the serving runner for a snapshot."
    Drop: "The serving runner's connection drops; its instance keeps running."
    LostRunner: "The runner is gone past the budget: the sweep asks the provider for
      a snapshot of the instance's disk, running or stopped."
    LostAtRest: "Only without the defence: the sweep reads a stopped instance at
      rest and puts the record to sleep with its older snapshot."
    Answer: "The snapshot answer commits 'stopping', or is dropped."
    Settle: "The provider reads the stopped generation at rest; the record sleeps."
    Sweep: "The leader stops a running instance that is not the record's serving key."
    Restore: "A point-in-time restore copies the record back as T holds it, under a
      new incarnation, and destroys every instance."
    RollForward: "The leader rewrites a record of another incarnation asleep under
      its own, keeping its snapshot."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-06T13:38:35.885Z
  config: tla/services/gateway/SandboxControllerLost.cfg
  modelDigest: 9d640f39816780daa955b3c7c2ecdf693ff607962aeb3b20202492fc725cafbf
  states: 631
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
# A lost runner's sandbox sleeps with all its work

[SandboxControllerLost.tla](../../tla/services/gateway/SandboxControllerLost.tla)
is a copy of [SandboxController.tla](../../tla/services/gateway/SandboxController.tla)
that differs only in its MODULE line (`scripts/state-docs/model-copies.test.mjs`
keeps them equal); this page checks scenario `lost`. The design is on
[sandbox-controller.md](sandbox-controller.md).

The sweep finds an `Awake` record whose runner has been gone past the
budget while its instance still runs. It asks the provider for a snapshot of
the disk (`LostRunner`) and commits `Stopping` with it only at the revision it
read. Two defences keep that snapshot from losing work:
- `HelloTouches`: an accepted hello writes the record even when the record is
  already `Awake` for that instance, so a runner that dials again before the
  answer lands moves the revision and the stale answer is dropped
  (`lifecycle::hello` sets `last_active_ms`).
- `RunsWaitForSnapshot`: no run starts in the sandbox from the leader's
  snapshot ask until its stop commits, so a sleep's snapshot holds every
  finished turn. In the model the answer commits and closes in one step; the
  code spans awaits (the runner's snapshot, then the provider's), so the
  controller holds the sandbox's runs (`RunnerLink::hold_runs`) from before
  the ask until it closes the connection, and releases the hold on every path
  that gives up. The hold belongs to the sandbox, not to a connection: a
  runner that dials again during the provider's snapshot gets a connection
  whose runs are still refused. The sweep's lost-runner snapshot takes the
  same hold before the provider's snapshot and skips the sandbox when a sleep
  already holds it. The hub refuses `launch` and `runBound` while the hold is
  on.
- `SnapshotHaltedDisk`: an instance the provider stopped (host maintenance, a
  reclaimed machine) still has its disk, so the sweep snapshots it like a
  running one; it puts a record to sleep without a snapshot only when the
  provider reports the instance gone.
- The model lets one snapshot ask be in flight at a time; the code's run hold
  is taken by one sleep at a time (`hold_runs` refuses a second), so one
  sleep giving up cannot release another's hold.

| Probe | Expected to break |
| --- | --- |
| Accept a returning runner's hello without writing the record | `CommittedWorkKept` |
| Start runs while the leader awaits the connection's snapshot | `CommittedWorkKept` |
| Put a lost runner's stopped instance to sleep without snapshotting its disk | `CommittedWorkKept` |
| Witness: a lost runner's sandbox goes to sleep with a snapshot | `Witness` |

## Adversary actions

Each row is an action of the model that the design text gives an adversary
or a fault, the defence that stops it, and the negative control that removes
that defence and must break the named rule.
`scripts/state-docs/adversary-actions.test.mjs` checks that each action and
defence is in the model and that the control removes the defence.

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Hello`: the lost runner dials again and runs turns before the provider's snapshot answer lands | `HelloTouches` | Accept a returning runner's hello without writing the record | `CommittedWorkKept` |
| `Run`: a turn starts on a connection while the leader awaits its snapshot | `RunsWaitForSnapshot` | Start runs while the leader awaits the connection's snapshot | `CommittedWorkKept` |
| `Drop`: the provider stops the lost runner's instance with its disk | `SnapshotHaltedDisk` | Put a lost runner's stopped instance to sleep without snapshotting its disk | `CommittedWorkKept` |

## What the model leaves out

An instance that dies with its disk loses the work since its last snapshot;
the model never loses an instance's disk.
