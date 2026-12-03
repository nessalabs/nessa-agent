---
id: gateway-sandbox-turn-team-connectors
title: "Team chats reach only team-owned connectors"
kind: statechart
status: proposed
parent: gateway
summary: "The sandbox-turn model with persistence tracked and only team- or
  org-owned connectors on offer: code a teammate leaves in the shared workspace
  never reaches a person's own connector sign-in."
sources:
  - docs/state/tla/services/gateway/SandboxTurn.tla
  - docs/adr/todo/1705-logical-gateway-per-organization.md
  - crates/nessa-conversation/src/application/service/turn_origins.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/SandboxTurnTeamConnectors.tla
  config: tla/services/gateway/SandboxTurnTeamConnectors.cfg
  steps:
    StartTurn: "The current leader starts a turn for one person: a fresh run and process."
    Adopt: "After a leader change the new leader adopts an interrupted turn as a new
      run."
    EndTurn: "The leader ends its live run; the runner kills the turn's user."
    Acquire: "A new leader takes the lease at epoch 2 and ends the runs of epoch 1."
    Kill: "The runner kills the processes of an ended run."
    Plant: "A process leaves persistence that runs code in a later run."
    Request: "A process asks for a connector call over its ACP channel."
    Send: "The checked connector call leaves the cell."
    DirectCall: "A process calls a connector with a token mounted in the sandbox."
    Commit: "A leader commits a record of a run it believes live."
    TokenOut: "A process's model token leaves the sandbox for another host."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-03T20:56:11.735Z
  config: tla/services/gateway/SandboxTurnTeamConnectors.cfg
  modelDigest: 8a0d5f84dba5c968a670aa2ebb7878227f6855592fa9af68295dfc9a3dbd734c
  states: 1896
  held:
    - TypeOK
    - CredentialIsCallersInitiator
    - AttributedToCaller
    - CallerLiveWhenAuthorised
    - NoCommitAfterTurnEnd
    - TokenOnlyToProxy
    - NoForeignPersonConnector
    - Witness
  broke: []
  unchecked: []
---
# Team chats reach only team-owned connectors

The sandbox-turn model with persistence tracked and only team- or org-owned connectors on offer: code a teammate leaves in the shared workspace never reaches a person's own connector sign-in.

[SandboxTurnTeamConnectors.tla](../../tla/services/gateway/SandboxTurnTeamConnectors.tla) is a copy of [SandboxTurn.tla](../../tla/services/gateway/SandboxTurn.tla) that differs only in its MODULE line (a page links one spec, and `scripts/state-docs/model-copies.test.mjs` keeps the two equal). The design and its contracts are on [Run teammates' turns in one team chat's sandbox](sandbox-turn.md).

## Scenarios

- `team`: Workspace code runs (the realistic world), persistence is tracked, and the leader offers only team- or org-owned connectors. One person plants (`OnePlanter`): a foreign-authored call needs only one planter, so a second adds states and no violation.

## Negative controls and witnesses

Each probe in `scripts/state-docs/probes/sandbox-turn.mjs` edits the spec in memory: it turns one
defence definition off, or puts a claim the model must be able to break into
the `Witness` slot (a witness shows a hard interleaving is reached, so the
invariants are not vacuous). Every probe narrows `ControlScope` to its
scenario; one whose counterexample needs only part of that scenario narrows it
further, so the rules it does not break are still checked under the 2,000-state
cap. The narrowing is named in the probe.

| Scenario | Probe | Expected to break |
| --- | --- | --- |
| `team` | Offer a person's own connector in a team chat | `NoForeignPersonConnector` |
| `team` | Accepted: a teammate's workspace code drives team connectors in my turn | `Witness` |
