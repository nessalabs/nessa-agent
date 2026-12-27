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
sourceRevision: 589bb9e0bd2db7ca9134e211de91fb548226c7ca
sources:
  - docs/state/tla/services/auth/SharedUseCredential.tla
  - crates/nessa-gateway-machines/src/agents/infrastructure/launched_credentials.rs
  - crates/nessa-gateway-machines/src/agents/infrastructure/launched_provider.rs
  - crates/nessa-sandbox-host/src/local_team/infrastructure/run.rs
  - crates/nessa-agent-launch/src/spec.rs
  - crates/nessa-conversation/src/application/resource_shares.rs
  - crates/nessa-conversation-stores/src/infrastructure/access_policy/cedar/shares.cedar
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
- the launch record (`LaunchedAgentCredentials`): what the running in-process agent started with, written by `LaunchedProvider::opening` for every in-process start (kept, keyed, or native) and never by a change of the stored credential. The launcher holds the record's lease on the session's event stream, so the record is retired when that process ends (`Park`) and a parked agent is asked about what its next start would run on;
- the grant store: whether a use share reaches the person ([share work](auth-resource-shares.md)).

When no in-process launch record is active for a conversation, `LaunchBillings::billing` reports `api_key` for team-owned chats (`OwnerRef::Group(_)`) on a gateway with team egress (`LocalTeamHosts` or `OrgSandboxService`) and an egress-launched agent (`LaunchAgent::of(agent)`), because the next start opens through team egress on the organization or team's model-account API key (`LocalTeamRun::answer` / `team_turn_facts` refuse `model_account_missing` when none is configured). While a pre-transfer personal in-process agent still holds a launch lease, `LaunchBillings::billing` checks `started_with` first and keeps reporting `subscription` until that process parks (enforced by `team_owned_chats_on_egress_gateway_are_billed_as_api_key_while_personal_chats_follow_credentials` and `native_in_process_launch_records_a_subscription_lease_until_retired`).

Cedar reads `context.agentCredential` from the launch record when an in-process agent runs, and from what a start would run on when it does not. A read that fails is refused.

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

- `a_running_claude_is_billed_by_what_it_started_with` (`nessa-server` `tests/composition/local_auth.rs`): records a start, switches the stored credential, and checks the record still answers what the start read until the next start.
- `team_owned_chats_on_egress_gateway_are_billed_as_api_key_while_personal_chats_follow_credentials` (`nessa-server` `tests/composition/local_auth.rs`): checks live personal-subscription leases take precedence over team egress until parked, parked team-egress chats resolve as `api_key`, personal and non-egress chats follow stored credentials, and store failures fail closed with `Unavailable`.
- `native_in_process_launch_records_a_subscription_lease_until_retired` (`nessa-gateway` `tests/agents/launched_provider.rs`): checks native in-process Codex opens record a `None` launch lease until dropped.
- `a_use_share_drives_nothing_when_the_agent_billing_is_unknown` (`nessa-conversation-stores` `tests/conversation/shares_policy.rs`): checks Cedar fails closed when billing is unavailable.
- Eval stories: `verification/eval/enterprise/stories/shares-comment-and-use-window.ts` (refuses use-share driving on a personal subscription chat) and `verification/eval/enterprise/stories/shares-use-team-key-and-usage.ts` (drives a team-owned chat via `use` share on the team's model key and checks recipient/team usage attribution).
