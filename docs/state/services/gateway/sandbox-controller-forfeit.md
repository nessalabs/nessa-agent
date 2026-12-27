---
id: gateway-sandbox-controller-forfeit
title: "A lost runner's generation is given up where only the runner can snapshot"
kind: statechart
status: proposed
parent: gateway
summary: "The sandbox-controller model where the provider makes a snapshot only
  from a connected runner (EC2): when the serving runner stays gone past the
  budget, the sweep gives the generation up with the snapshot the record already
  holds and stops the instance. The give-up commits only at the revision the
  runner was found lost at, so a runner that dialled again keeps its
  generation."
sources:
  - docs/state/tla/services/gateway/SandboxControllerForfeit.tla
  - crates/nessa-sandbox/src/domain/lifecycle.rs
  - crates/nessa-sandbox/src/application/controller.rs
  - crates/nessa-sandbox-host/src/sandbox_runner/hub.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/SandboxControllerForfeit.tla
  config: tla/services/gateway/SandboxControllerForfeit.cfg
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
    LostRunner: "The runner is gone past the budget: the sweep decides to give the
      generation up with the snapshot the record holds, at the revision it
      read."
    Forfeit: "The give-up commits 'stopping' with the kept snapshot, or is dropped
      because the record moved."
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
  date: 2026-12-06T13:38:34.865Z
  config: tla/services/gateway/SandboxControllerForfeit.cfg
  modelDigest: 35af7a86c8e41dbe4b269b109c0e7609761fe38c943fa420208fdafea5817b87
  states: 732
  held:
    - TypeOK
    - ResetForgets
    - CommittedWorkKept
    - ForfeitOnlyLost
    - NoRetiredKeyAsked
    - NoWakeAfterDelete
    - Witness
  broke: []
  unchecked: []
---
# A lost runner's generation is given up where only the runner can snapshot

[SandboxControllerForfeit.tla](../../tla/services/gateway/SandboxControllerForfeit.tla)
is a copy of [SandboxController.tla](../../tla/services/gateway/SandboxController.tla)
that differs only in its MODULE line (`scripts/state-docs/model-copies.test.mjs`
keeps them equal); this page checks scenario `forfeit`. The design is on
[sandbox-controller.md](sandbox-controller.md), and the provider that can
snapshot a lost runner's disk is on
[sandbox-controller-lost.md](sandbox-controller-lost.md).

Some providers make a snapshot only when the runner inside the instance
uploads it. EC2 is one: it has no way to run a command in an instance from
outside. They declare `SnapshotMode::RunnerUpload`. When such a runner stays
gone past the lost-runner budget, no snapshot of its disk can ever be made, so
asking for one would fail on every sweep and the instance would run, and cost
money, for ever.

The sweep instead gives the generation up (`lifecycle::give_up`): one fenced
write puts the record in `Stopping` with the snapshot it already holds, the
connection is closed, and the provider is asked to stop the instance. The
existing `Settle` step then puts the record to sleep. The next wake starts
the next generation from that older snapshot. The work the lost generation
did since that snapshot is lost, and the audit record `RunnerGivenUp` says so.

One defence keeps a healthy generation from being given up:

- `ForfeitAtRevision`: the give-up commits only at the revision the sweep
  read when it found the runner lost. A runner that dials again in between
  writes the record (`HelloTouches`), so the give-up is dropped and the
  generation keeps running.

The sweep waits its own budget before it gives up (`Budgets::give_up`, five
minutes), longer than the lost-runner budget of the providers that can still
snapshot the disk (90 seconds). Giving up loses work, so a runner cut off for
a minute or two gets the time to dial again; the price is that a chat whose
instance really died shows "Machine unreachable" for those five minutes, and
the instance is paid for that long. A provider that can snapshot a lost
runner's disk never takes this path.

## Checked in code

- `crates/nessa-sandbox/tests/controller.rs`:
  `a_lost_runner_only_it_could_snapshot_is_given_up_with_the_last_snapshot`
  (not before the budget, one audited write, the kept snapshot is not
  deleted, the next wake restores it),
  `a_runner_that_dials_again_is_not_given_up`, and
  `a_failing_audit_fails_the_give_up_but_the_instance_is_still_stopped` (the
  sweep answers the audit failure; the record, the close and the stop still
  happen).
- `crates/nessa-sandbox/tests/ec2.rs`:
  `spec_esbx_009_a_lost_runners_disk_cannot_be_snapshotted`.
- Stress step `sandboxEc2` runs a `SandboxController` over the EC2 adapter and
  the fake EC2 API: a slept generation, a second one whose runner is lost,
  nothing given up after two minutes, the give-up after the budget with the
  first snapshot kept and the instance stopped, and a third generation that
  holds the first one's work. With the adapter declaring `RunnerArchive` the
  step fails: every sweep answers `Unavailable` and the instance keeps
  running.

| Probe | Expected to break |
| --- | --- |
| Give a generation up whenever its record is awake, whatever revision its runner was found lost at | `ForfeitOnlyLost` |
| Accept a returning runner's hello without writing the record, where only the runner can snapshot | `ForfeitOnlyLost` |
| Witness: a chat wakes again after its lost generation was given up | `Witness` |

## Adversary actions

Each row is an action of the model that the design text gives an adversary
or a fault, the defence that stops it, and the negative control that removes
that defence and must break the named rule.
`scripts/state-docs/adversary-actions.test.mjs` checks that each action and
defence is in the model and that the control removes the defence.

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Hello`: the lost runner dials again before the give-up commits | `ForfeitAtRevision` | Give a generation up whenever its record is awake, whatever revision its runner was found lost at | `ForfeitOnlyLost` |
| `Hello`: the lost runner dials again and its hello leaves the record as it was | `HelloTouches` | Accept a returning runner's hello without writing the record, where only the runner can snapshot | `ForfeitOnlyLost` |

## What the model leaves out

How long the sweep waits before it gives up, and the provider's stop of the
given-up instance failing: the sweep asks again while the record is
`Stopping`, as it does after a sleep.
