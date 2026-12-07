---
id: sdk-mid-turn-input-codex
title: Send a message into a running Codex turn, and stop it
kind: statechart
status: proposed
parent: sdk
summary: The mid-turn input rules checked with Codex's adapter behaviour. A
  steer with no turn running starts a turn Nessa cannot see the end of, so the
  binding restarts the agent and sends the message as its next prompt.
sources:
  - docs/state/tla/services/sdk/MidTurnInputCodex.tla
  - crates/nessa-sdk/src/infrastructure/acp/executions/worker.rs
diagramLinks: {}
model:
  spec: tla/services/sdk/MidTurnInputCodex.tla
  config: tla/services/sdk/MidTurnInputCodex.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-07T05:00:15.464Z
  config: tla/services/sdk/MidTurnInputCodex.cfg
  modelDigest: 6d10951b109eabdfe37398165528809c992d67d107f0ecf2713ef037ee9a499a
  states: 1695
  held:
    - TypeOK
    - NoFold
    - NoLeak
    - AnsweredRan
    - NothingStranded
  broke: []
  unchecked: []
---
# Send a message into a running Codex turn, and stop it

The rules, states and model are on the [main page](mid-turn-input.md). This
page checks the same model, copied as
[MidTurnInputCodex.tla](../../tla/services/sdk/MidTurnInputCodex.tla), with
`Vendor = "codex"`.

codex-acp answers a steer that finds no running turn by starting a turn of
its own (`startedNewTurn`). That turn ends with no prompt answer, so Nessa
cannot tell when the agent is free again, and a prompt sent while it runs
would be folded into it. The binding therefore marks the message
interrupted, restarts the agent, and resumes it. The probe that sends the
message again without a restart breaks `NoFold` here.
