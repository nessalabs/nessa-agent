---
id: gateway-sandbox-controller-restore
title: "A restored sandbox record wakes under the new store incarnation"
kind: statechart
status: proposed
parent: gateway
summary: "The sandbox-controller model in its restore scope: a point-in-time
  restore copies back a record written under the old incarnation and destroys
  every instance; the controller rewrites the record asleep under its own
  incarnation before any other decision, so its next wake never asks for a key
  the restore destroyed."
sources:
  - docs/state/tla/services/gateway/SandboxControllerRestore.tla
  - crates/nessa-sandbox/src/domain/lifecycle.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/SandboxControllerRestore.tla
  config: tla/services/gateway/SandboxControllerRestore.cfg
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
      a snapshot of the instance's disk."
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
  date: 2026-12-06T13:38:37.044Z
  config: tla/services/gateway/SandboxControllerRestore.cfg
  modelDigest: 318e1214af1fe5dd3fc2343eff7fcd2d860617cfaedbf64f6fc2be5155eb64f4
  states: 1593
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
# A restored sandbox record wakes under the new store incarnation

[SandboxControllerRestore.tla](../../tla/services/gateway/SandboxControllerRestore.tla)
is a copy of [SandboxController.tla](../../tla/services/gateway/SandboxController.tla)
that differs only in its MODULE line (`scripts/state-docs/model-copies.test.mjs`
keeps them equal); this page checks scenario `restore`. The design is on
[sandbox-controller.md](sandbox-controller.md).

| Probe | Expected to break |
| --- | --- |
| Wake a restored record under the incarnation it was written in | `NoRetiredKeyAsked` |
| Witness: the sandbox wakes again after a restore | `Witness` |

## Adversary actions

Each row is an action of the model that the design text gives an adversary
or a fault, the defence that stops it, and the negative control that removes
that defence and must break the named rule.
`scripts/state-docs/adversary-actions.test.mjs` checks that each action and
defence is in the model and that the control removes the defence.

The reset and destroy adversary actions are on [sandbox-controller.md](sandbox-controller.md).

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Restore`: a restore copies back a record whose generation the old incarnation already passed | `RollForwardStore` | Wake a restored record under the incarnation it was written in | `NoRetiredKeyAsked` |
