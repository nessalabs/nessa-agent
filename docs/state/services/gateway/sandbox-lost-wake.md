---
id: gateway-sandbox-lost-wake
title: "A lost wake leaves at most an orphan the leader refuses, and a restore
  never asks for a destroyed key"
kind: statechart
status: proposed
parent: gateway
summary: "The sandbox-lifecycle model in its lost-wake scope: a wake times out,
  the abandoned generation comes up late, and its runner dials; the leader
  refuses any runner but the record's generation and sweeps the orphan. In its
  restore scope the record rolls back to T and every instance is destroyed; keys
  that name the store incarnation are never reused."
sources:
  - docs/state/tla/services/gateway/SandboxLostWake.tla
  - crates/nessa-sandbox/src/application/controller.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/SandboxLostWake.tla
  config: tla/services/gateway/SandboxLostWake.cfg
  steps:
    Wake: "The current leader records the sandbox waking at the next generation and
      asks the provider to start it."
    Start: "A start ask lands, possibly after the wake was abandoned."
    WakeTimeout: "The controller gives up on a wake, records the sandbox asleep and
      asks that generation to stop."
    Sweep: "The current leader asks the provider to stop a running instance that is
      not the record's generation."
    Hello: "An instance's runner dials; the leader accepts only the record's
      generation."
    Output: "A run's output frame reaches the leader over an accepted connection."
    Restore: "The deployment's schemas are copied back to T in place, with a new
      incarnation; every instance is destroyed and its key retired."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T12:51:35.533Z
  config: tla/services/gateway/SandboxLostWake.cfg
  modelDigest: 42eb030deba148ce44a79638c937bc8d89e11ca78cec21b1e78d4335250a31d5
  states: 1195
  held:
    - TypeOK
    - CommitFromCurrentRun
    - OneRunAtATime
    - NoStopUnderLiveRun
    - CommittedWorkKept
    - NoRetiredKeyAsked
    - Witness
  broke: []
  unchecked: []
---
# A lost wake leaves at most an orphan the leader refuses

[SandboxLostWake.tla](../../tla/services/gateway/SandboxLostWake.tla) is a copy
of [SandboxLifecycle.tla](../../tla/services/gateway/SandboxLifecycle.tla) that
differs only in its MODULE line (`scripts/state-docs/model-copies.test.mjs`
keeps them equal); this page checks scenario `lost` (one turn, wakes may time
out, no sleep) and scenario `restore` (one turn, no leader change; a
point-in-time restore rolls the record and its generation counter back to T
and destroys every instance). The design is on [sandbox-lifecycle.md](sandbox-lifecycle.md).

| Probe | Expected to break |
| --- | --- |
| The leader accepts a hello from any running instance | `CommitFromCurrentRun` |
| Witness: an abandoned wake comes up late beside the serving generation | `Witness` |
| Witness: an output is committed after a lost wake | `Witness` |
| Name instance keys by generation only, so a restore that rolls the counter back asks for a destroyed key | `NoRetiredKeyAsked` |
| Witness: the sandbox wakes again after a restore | `Witness` |

## Adversary actions

Each row is an action of the model that the design text gives an adversary
or a fault, the defence that stops it, and the negative control that removes
that defence and must break the named rule.
`scripts/state-docs/adversary-actions.test.mjs` checks that each action and
defence is in the model and that the control removes the defence.

The leader-change and sleep adversary actions are on [sandbox-lifecycle.md](sandbox-lifecycle.md).

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Start`: an abandoned wake comes up late beside the serving generation | `HelloChecksGen` | The leader accepts a hello from any running instance | `CommitFromCurrentRun` |
| `Restore`: a restore rolls the generation counter back to T | `KeyHasIncarnation` | Name instance keys by generation only, so a restore that rolls the counter back asks for a destroyed key | `NoRetiredKeyAsked` |
