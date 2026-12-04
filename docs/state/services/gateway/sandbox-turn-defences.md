---
id: gateway-sandbox-turn-defences
title: "Each per-turn sandbox defence is needed"
kind: statechart
status: proposed
parent: gateway
summary: "The sandbox-turn model in two smaller worlds, one where a person's own
  connectors are reachable and one where no workspace content runs code, so each
  per-turn defence can be switched off and shown to matter."
sources:
  - docs/state/tla/services/gateway/SandboxTurn.tla
  - docs/adr/todo/1705-logical-gateway-per-organization.md
  - crates/nessa-conversation/src/application/service/turn_origins.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/SandboxTurnDefences.tla
  config: tla/services/gateway/SandboxTurnDefences.cfg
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
  date: 2026-12-03T21:30:01.471Z
  config: tla/services/gateway/SandboxTurnDefences.cfg
  modelDigest: df302787c9dd03770e0141b37cde9101cd7f79f87118a4b719ca799100fa1da8
  states: 1402
  held:
    - TypeOK
    - CredentialIsCallersInitiator
    - AttributedToCaller
    - CallerLiveWhenAuthorised
    - NoCommitAfterTurnEnd
    - TokenOnlyToProxy
    - IdealNoForeignAuthorship
    - TokenNotSentByOthersConfig
    - Witness
  broke: []
  unchecked: []
---
# Each per-turn sandbox defence is needed

The sandbox-turn model in two smaller worlds, one where a person's own connectors are reachable and one where no workspace content runs code, so each per-turn defence can be switched off and shown to matter.

[SandboxTurnDefences.tla](../../tla/services/gateway/SandboxTurnDefences.tla) is a copy of [SandboxTurn.tla](../../tla/services/gateway/SandboxTurn.tla) that differs only in its MODULE line (a page links one spec, and `scripts/state-docs/model-copies.test.mjs` keeps the two equal). The design and its contracts are on [Run teammates' turns in one team chat's sandbox](sandbox-turn.md).

## Scenarios

- `persons`: A smaller world for the per-turn defences: a person's own connectors are reachable and persistence is projected away, which is sound for every rule except the authorship rules (planted code and redirects feed only the author field).
- `ideal`: No other workspace content runs code and persistence is tracked. It isolates the two defences that matter only here, git hooks off and the agent's native config read-only, through `IdealNoForeignAuthorship`.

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
| `persons` | Run every turn as one Unix user with one HOME | `CallerLiveWhenAuthorised`, `AttributedToCaller`, `CredentialIsCallersInitiator` |
| `persons` | Also write the MCP grant to a workspace file, processes outlive turns (one epoch) | `CallerLiveWhenAuthorised`, `AttributedToCaller`, `CredentialIsCallersInitiator` |
| `persons` | Also write the MCP grant to a workspace file, processes killed at turn end | `CallerLiveWhenAuthorised`, `AttributedToCaller`, `CredentialIsCallersInitiator` |
| `persons` | Name only the conversation in the grant, processes outlive turns (one epoch) | `CallerLiveWhenAuthorised`, `AttributedToCaller`, `CredentialIsCallersInitiator` |
| `persons` | Name the turn but not the epoch in the grant | `CallerLiveWhenAuthorised`, `AttributedToCaller` |
| `persons` | Keep the grant valid until the epoch ends, processes outlive turns (one epoch) | `CallerLiveWhenAuthorised` |
| `persons` | Pick the connector credential from the caller's claim | `CredentialIsCallersInitiator` |
| `persons` | Mount the initiator's connector token in the sandbox, processes outlive turns (one epoch) | `CallerLiveWhenAuthorised` |
| `persons` | Mount the initiator's connector token in the sandbox, processes killed at turn end | `CallerLiveWhenAuthorised` |
| `persons` | Let the store accept a write below its fence | `NoCommitAfterTurnEnd` |
| `persons` | Let the sandbox reach any host | `TokenOnlyToProxy` |
| `persons` | Accepted: a deposed leader's checked call leaves after the leader change | `Witness` |
| `persons` | Witness: a connector call leaves the cell | `Witness` |
| `persons` | Witness: the store accepts a commit | `Witness` |
| `persons` | Witness: a run adopted after a leader change calls a connector | `Witness` |
| `persons` | Witness: the second person's turn calls a connector | `Witness` |
| `ideal` | Leave workspace git hooks on (one epoch) | `IdealNoForeignAuthorship` |
| `ideal` | Let the agent user write its native config (one epoch) | `IdealNoForeignAuthorship` |
| `ideal` | Writable native config and open egress (one epoch) | `TokenNotSentByOthersConfig`, `TokenOnlyToProxy`, `IdealNoForeignAuthorship` |
