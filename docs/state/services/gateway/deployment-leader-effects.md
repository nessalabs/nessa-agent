---
id: gateway-deployment-leader-effects
title: "External effects are at least once, keyed by intent"
kind: statechart
status: proposed
parent: gateway
summary: "The leader model with external effects: the leader re-checks its lease
  before each effect, and every duplicate of one intent carries the same
  idempotency key, which is what makes a deposed leader's late send safe."
sources:
  - docs/state/tla/services/gateway/DeploymentLeader.tla
  - docs/adr/todo/1705-logical-gateway-per-organization.md
  - crates/nessa-deployment/src/domain/epoch.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/DeploymentLeaderEffects.tla
  config: tla/services/gateway/DeploymentLeaderEffects.cfg
  steps:
    Expire: "The lease store's deadline passes; the holder is not told."
    Acquire: "A process takes the free lease at the next epoch."
    Raise: "The new leader raises one store's own fence to its epoch, or is refused."
    Replay: "The new leader reads one store once every fence is raised."
    Repair: "The new leader copies a decision found in the records into a store that
      lacks it."
    Adopt: "The new leader tells the sandbox runner its epoch."
    Decide: "A ready leader decides one write set over all stores."
    Write: "The leader applies the next store of its write set, which answers
      Applied, Stale or Deposed."
    EffCheck: "The leader re-checks with the lease store before an external effect."
    EffSend: "The external effect reaches the outside, keyed by its intent."
    SendCmd: "A ready leader sends the sandbox a command stamped with its epoch."
    AcceptOut: "The leader commits a sandbox output to the record store."
    SbAdopt: "The runner adopts a newer controller epoch."
    SbAct: "The runner acts on one command."
    SbEmit: "The runner's work finishes with an output stamped by its command's epoch."
    DropWake: "A wake to the follower is lost."
    OnWake: "The follower wakes and re-reads the registry store."
    Poll: "The follower polls the registry store."
    OnDataWake: "The follower applies a change carried in a wake (a control only)."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T17:07:04.369Z
  config: tla/services/gateway/DeploymentLeaderEffects.cfg
  modelDigest: 2992e856ae9831f503be506665283c2507c3f32dd6b9d527367f327e8ed64727
  states: 741
  held:
    - EpochMonotonePerStore
    - OneWriterPerEpoch
    - NoCommitAfterReplay
    - NoTornDecision
    - WholeWritesReplayed
    - EffectDuplicatesShareKey
    - NoEffectAfterSuccessor
    - Witness
  broke: []
  unchecked: []
---
# External effects are at least once, keyed by intent

The leader model with external effects: the leader re-checks its lease before each effect, and every duplicate of one intent carries the same idempotency key, which is what makes a deposed leader's late send safe.

[DeploymentLeaderEffects.tla](../../tla/services/gateway/DeploymentLeaderEffects.tla) is a copy of [DeploymentLeader.tla](../../tla/services/gateway/DeploymentLeader.tla) that differs only in its MODULE line (a page links one spec, and `scripts/state-docs/model-copies.test.mjs` keeps the two equal). The design and its contracts are on [One leader per org deployment, fenced at every store](deployment-leader.md).

## Scenarios

- `effects`: Processes `a1` and `b1`, decisions and external effects. `NoEffectAfterSuccessor` holds only under the timing assumption that a pause between the lease check and the send is shorter than the lease left; the controls show the idempotency key, not the check, is what makes a late send safe.

## Negative controls and witnesses

Each probe in `scripts/state-docs/probes/deployment-leader.mjs` edits the spec in memory: it turns one
defence definition off, or puts a claim the model must be able to break into
the `Witness` slot (a witness shows a hard interleaving is reached, so the
invariants are not vacuous). Every probe narrows `ControlScope` to its
scenario; one whose counterexample needs only part of that scenario narrows it
further, so the rules it does not break are still checked under the 2,000-state
cap. The narrowing is named in the probe.

| Scenario | Probe | Expected to break |
| --- | --- | --- |
| `effects` | Key an effect per sender, not by its intent | `EffectDuplicatesShareKey` |
| `effects` | Send an effect without re-checking the lease | `NoEffectAfterSuccessor` |
| `effects` | Let a pause between the lease check and the send outlast the lease | `NoEffectAfterSuccessor` |
| `effects` | Witness: with an unbounded pause, a zombie's effect lands after the new leader's | `Witness`, `NoEffectAfterSuccessor` |
