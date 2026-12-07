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
  date: 2026-12-07T05:06:35.967Z
  config: tla/services/sdk/MidTurnInputCodex.cfg
  modelDigest: def09a484af4e7c19e09966d97c98a24e35422cfc81d8f3bf0cd5a6e10023557
  states: 1521
  held:
    - TypeOK
    - NoFold
    - NoLeak
    - NoRegive
    - CancelledNeverRuns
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
would be folded into it. The binding therefore ends the message as failed
("may not have reached the agent"), never sends it again, and restarts the
agent before the next prompt. The probe that sends the message again without
a restart breaks `NoFold` here.

On Codex, Stop while a steer waits for its reply would also be safe with a
plain cancel: the late reply owes a restart anyway. The binding still closes
the adapter at once, so the message shows as cancelled, the way Stop reads
on Claude, instead of failing a moment later.
