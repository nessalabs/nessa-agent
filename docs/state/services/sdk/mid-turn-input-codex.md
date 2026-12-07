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
  date: 2026-12-07T04:46:42.295Z
  config: tla/services/sdk/MidTurnInputCodex.cfg
  modelDigest: 801cedec058d8dfa1fbab07b28d1972b094826a1c9c91406c12272ea5d6cbf20
  states: 940
  held:
    - TypeOK
    - NoFold
    - NoLeak
    - NothingStranded
    - OneSteerAtATime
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
would be folded into it. The binding therefore restarts the agent before it
sends the message as the next prompt. The probe that drops this restart
breaks `NoFold` here.
