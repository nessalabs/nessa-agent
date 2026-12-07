---
id: auth-shared-use-credential
title: What a shared chat's agent runs on
kind: statechart
status: implemented
summary: A person a share lets use a chat drives it only while its agent runs on
  an API key, never on the owner's personal subscription. The fact is what the
  running agent started with, recorded at each start; with none running, what
  the next start would read. A changed stored credential applies from the next
  start.
parent: auth
sources:
  - docs/state/tla/services/auth/SharedUseCredential.tla
  - crates/nessa-gateway/src/agents/infrastructure/launched_credentials.rs
  - crates/nessa-gateway/src/agents/infrastructure/vendors/claude/credentialed.rs
  - crates/nessa-conversation/src/application/resource_shares.rs
  - crates/nessa-conversation/src/infrastructure/access_policy/cedar/shares.cedar
  - crates/nessa-server/src/composition/local_auth.rs
diagramLinks: {}
model:
  spec: tla/services/auth/SharedUseCredential.tla
  config: tla/services/auth/SharedUseCredential.cfg
  steps:
    Init: Nothing is shared, no agent runs, and a credential is stored.
    SetKey: The owner stores an API key for the agent, or signs it in with their own
      subscription. A running agent keeps what it started with.
    Launch: The owner's own work starts the agent, and the start records what it read.
    Park: An idle agent's process ends.
    SetShare: Someone in the owner shares the chat with B to use, or stops it, which
      stops B's turn.
    StartTurnB: B starts a turn. A parked agent is started for it.
    Check: A call of B's turn takes the guard and asks Cedar again. A refused call
      stops the turn.
    Start: The call starts and the guard is let go.
    EndTurn: B's turn ends.
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-03T22:51:15.997Z
  config: tla/services/auth/SharedUseCredential.cfg
  modelDigest: 50fa4a646275df684f16f5c0580545bcb0d8284f8cd468c7e13fc56161d89cf8
  states: 16
  held:
    - TypeOK
    - RoleRespected
  broke: []
  unchecked: []
---
# What a shared chat's agent runs on

A person a chat is shared with to use drives it only while the chat's agent runs on an API key. A teammate never prompts on the owner's personal subscription. Read and comment do not depend on it.

Three authorities decide it, each read when asked and never copied:

- the gateway's agent credentials: what is stored for the agent now;
- the launch record (`LaunchedAgentCredentials`): what the running agent started with, written by every start and never by a change of the stored credential. The launcher holds the record's lease on the session's event stream, so the record is retired when that process ends (`Park`) and a parked agent is asked about what its next start would read;
- the grant store: whether a use share reaches the person ([share work](auth-resource-shares.md)).

Cedar reads `context.agentCredential` from the launch record when the agent runs, and from what a start would read when it does not. A read that fails is refused.

```mermaid
stateDiagram-v2
    [*] --> Parked
    Parked --> Running: a start records what it read
    Running --> Parked: idle, the process ends
    Running --> Running: the stored credential changes, the record does not
```

- `RoleRespected`: B starts a turn or a call only through a use share, on an agent that runs on an API key.

## Model coverage

The model follows one person, B, one use share and the chat's agent: what is stored, whether a process runs, and what it started with. Share rows, teams and end times are in [share work](auth-resource-shares.md), which takes the agent to run on a key. Deadlock checking is off.

## Negative controls

`scripts/state-docs/probes/resource-shares.mjs` removes one guard at a time, and each must break `RoleRespected`:

- let a use share drive a chat whose agent runs on its owner's subscription
- ask about the stored credential instead of what the running agent started with

## Tests

`a_running_claude_is_billed_by_what_it_started_with` (`nessa-server` `tests/composition/local_auth.rs`) records a start, switches the stored credential, and checks the record still answers what the start read until the next start. `a_use_share_drives_nothing_when_the_agent_billing_is_unknown` checks the check fails closed. The stress step `resourceShareUse.mjs` drives a use share on Claude (an API key there) and is refused on Codex (a subscription).
