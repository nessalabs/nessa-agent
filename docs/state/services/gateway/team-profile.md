---
id: gateway-team-profile
title: "Edit a team's agent profile while its chats run"
kind: statechart
status: mixed
sourceRevision: "b2b59840610d741f20910e841326f72bcc3c9272"
parent: gateway
summary: "A team chat's turn fixes its owning team, model and payer at turn
  start; a connector call is decided against the profile's attachments at the
  moment of the call; only team- or org-owned connectors can be attached, and a
  chat can only be bound to a profile its owning team may use, so a person's own
  sign-in never reaches a connector from a team chat."
sources:
  - docs/state/tla/services/gateway/TeamProfile.tla
  - docs/adr/todo/1705-logical-gateway-per-organization.md
  - crates/nessa-server/src/composition/mcp_servers.rs
  - design/features/gateway/team-profiles.md
  - crates/nessa-conversation/src/application/agent_profiles.rs
  - crates/nessa-conversation/src/application/service/sharing/team_profiles.rs
  - crates/nessa-conversation/src/application/service/sharing/team_registry.rs
  - crates/nessa-conversation-stores/src/infrastructure/agent_profiles/mod.rs
  - crates/nessa-conversation-stores/src/infrastructure/access_policy/cedar/profiles.cedar
  - crates/nessa-mcp-authorization/src/application/team_connectors.rs
  - crates/nessa-gateway-people/src/team/profiles.rs
  - crates/nessa-gateway-people/src/team/connectors.rs
  - crates/nessa-server/src/composition/profiles.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/TeamProfile.tla
  config: tla/services/gateway/TeamProfile.cfg
  steps:
    Attach: "A connector is attached to the profile (Cedar connector.attach)."
    Detach: "A connector is detached."
    SetModel: "The profile's model changes."
    Transfer: "The chat moves to another team (owners.set)."
    Align: "Before a person's team turn, the leader moves the chat to the profile's
      agent and model, only while no turn runs."
    PersonSets: "Control only: a person changes a team chat's agent or model."
    Resolve: "A submission reads the chat's owning team before it opens the agent."
    StartTurn: "The leader writes the turn record: owning team (read again with
      owner moves held until the save), the agent and model the session runs,
      attachments now."
    EndTurn: "The turn ends."
    Request: "The agent sends a model request."
    Call: "The leader sends a connector call the agent asked for."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-06T13:10:35.134Z
  config: tla/services/gateway/TeamProfile.cfg
  modelDigest: 36ff3736c406d6592fc659caeff7c163c502d373b5c9da029c95d99c5de9d17b
  states: 552
  held:
    - TypeOK
    - NoPersonCredential
    - CallOwnedByTurnTeamOrOrg
    - AttachedAtCall
    - ModelFixedPerTurn
    - FactsNameOwnerAtSave
    - Witness
  broke: []
  unchecked: []
---
# Edit a team's agent profile while its chats run

An `AgentProfile` belongs to a team or to the org. It names the agent, the
model and the connectors attached. A team chat is bound to one profile its
owning team may use (owned by that team or by the org). Who pays is not on
the profile: it is the owning team's `model_use` (ModelEgress).

## Which profile a binding request leaves behind

An explicit pick can replace the current binding. The composer's implicit
default is accepted only while the chat is unbound. The binding store records
the request outcome in the same transaction as the binding change. If the
reply is lost, a retry from the same caller returns the recorded outcome and
keeps the current binding, including a teammate's later choice. Erasing a chat
also erases its profile binding receipts.

The binding service regression exercises these orderings. The existing rule
model covers the running turn and connector behavior below.

## What a running turn keeps and what it does not

| Fact | When it is read | Authority |
| --- | --- | --- |
| Owning team, payer, initiator | once, at turn start, into the turn record | turn record (event store, leader-fenced) |
| Agent and model | once, at turn start, into the turn record | turn record |
| Connector set the agent is offered | at provider open (the MCP server list is fixed for that open, `McpServerSource::servers_for`) | profile row; a team chat is offered nothing else |
| Whether a connector call may be sent | at each call | profile row, read by the leader |

So a detach stops the next call even inside a running turn; an attach is
seen from the next provider open; a model change applies from the next turn.

```mermaid
stateDiagram-v2
    [*] --> Unbound
    Unbound --> Bound: eligible explicit pick or implicit default / record binding and outcome
    Bound --> Bound: explicit pick / apply and record outcome
    Bound --> Bound: implicit default / keep binding and record no-op
    Bound --> Bound: retry / return recorded outcome
    Bound --> Running: StartTurn / record team, payer, model
    Running --> Running: Call c / c attached now
    Running --> Running: Call c / refused, c detached
    Running --> Bound: EndTurn
    Bound --> Bound: Attach (team/org-owned only), Detach, SetModel
    Bound --> Bound: Transfer to T2 (profile usable by T2)
```

## What the model shows about the design

- **The attach rule is the defence that keeps a person's sign-in out.** The
  leader's call path checks only "attached now"; if a person-owned connector
  could be attached, it would be used (`NoPersonCredential`). Cedar
  `connector.attach` forbids it, and `connector.use` forbids it again at the
  call (defence in depth, tested on its own).
- **Resolve the connector set at each call.** A set snapshotted at turn start
  keeps using a connector the team detached (`AttachedAtCall`).
- **A team turn is offered its profile's connectors only.** If a team
  chat's provider open also listed its members' own servers, the member's
  sign-in would be used through the personal relay, which asks no profile
  (`NoPersonCredential`). The stand-in list for a group-owned chat is built
  from the profile alone (`TeamStandInsOnly`), and the relay refuses any
  other name for that chat. A session opened while the chat was a person's
  re-reads before each request that it still is (`PersonalRechecksChat`),
  so a chat moved to a team while its session stays open leaves them too.
- **Moving a chat must re-check its agentProfiles.** With neither the transfer nor
  the turn start checking that the owning team may use the profile, a chat
  moved to T2 keeps calling with T1's connector (`CallOwnedByTurnTeamOrOrg`).
  One of the two checks is enough; the plan keeps the turn-start check as
  the authority and the transfer check for a clear error.
- **The model comes from the turn record** (`ModelFixedPerTurn`), as the
  payer does in ModelEgress.

## What is built

`mixed`: the registry, the binding, both profile checks, the team-only
stand-in list and the call-time connector check are built; the turn record's
model is P2-5a's.

- `Attach` is Cedar `connector.attach` with `profile.no_person_connector`
  (`AttachTeamOrOrgOnly`), asked by `ConversationService::change_profile`.
- `Transfer` re-checks the profile in `plan_profile_moves`
  (`TransferChecksProfile`): a move to a team needs a profile that team may
  use, and a move to a person unbinds. The binding and the owner are two
  stores: a transfer checks before it writes, moves first and binds after,
  and a repeat of a cut-short transfer finishes it. It plans only over the
  chats it moves. A fork or an agent-made thread takes its source's profile
  under the owner lock when Cedar lets its owner use it.
- `StartTurn` reads the binding and the profile set in `turn_profile` before
  any agent opens (`StartChecksProfile`), refusing `profile_required` or
  `profile_not_usable`. It returns `(profile, revision)`; P2-5a's turn record
  takes them, and until it does a turn runs on the chat's own agent and model.
- The provider open (`TeamStandInsOnly`) asks `ConversationService::team_session`:
  a person's chat gets the configured servers; a team's chat gets a stand-in
  for each remote connector its profile has now and the built-in servers that
  do not act with a person's sign-in (`BuiltInServer::person_credentials`).
  The relay reads the same list at each hello, so a stand-in for anything
  else is refused, and opens the connector under the team's credential
  (`TeamConnectorOwner::bearer`, one authorization per session).
- `Call` (`ResolveAtCall`, `PersonalRechecksChat`): the check sits on the
  session's connection (`CallGate`, set once the handshake is done), so every
  sender passes it: the harness's stand-in, an MCP App's tool call and its
  resource reads. A team connector's request that reaches what the server
  holds asks `ConversationService::connector_use` (the profile read now, the
  connector owned by the chat's team or the organization, Cedar
  `connector.use` for the turn running then); its listings ask only that the
  profile still has it. A person's session asks that the chat is still a
  person's. A refusal answers JSON-RPC error -32001 and sends nothing. The model's
  `ModelFixedAtStart` lands with P2-5a's turn facts.

Profiles, connectors and bindings are one fenced store (`team_profiles`), so
a removal's in-use check and an attach's connector check are read in the
transaction that writes. Every write holds one lock per organization (a
Postgres advisory lock; SQLite write transactions are already serial).

## Bounded rule model

Teams T1, T2 and the org; connectors cT1, cOrg and a's own cA; two turns run
one at a time; one connector call or one model request per behaviour.
Scenarios `connectors` and `model`. 464 distinct states. A deposed leader's
late call is SandboxTurn's (contract 18) and is not repeated here.

## Adversary actions

Each row is an action of the model that the design text gives an adversary
or a fault, the defence that stops it, and the negative control that removes
that defence and must break the named rule.
`scripts/state-docs/adversary-actions.test.mjs` checks that each action and
defence is in the model and that the control removes the defence.

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `StartTurn`: a team turn opens with its members' own MCP servers too | `TeamStandInsOnly`, `PersonalRechecksChat` | Open a team turn with its members' personal MCP servers, admitted once at open | `NoPersonCredential` |
| `Attach`: a person attaches their own sign-in to a team profile | `AttachTeamOrOrgOnly` | Let a person attach their own sign-in to a team profile | `NoPersonCredential` |
| `Detach`: an admin detaches a connector while a turn runs | `ResolveAtCall` | Resolve the connector set once at turn start | `AttachedAtCall` |
| `SetModel`: the profile's model changes while a turn runs | `ModelFixedAtStart` | Read the model from the profile on every request | `ModelFixedPerTurn` |
| `Transfer`: the chat moves to a team that may not use its profile | `TransferChecksProfile`, `StartChecksProfile` | Move a chat to another team and start turns without checking its profile | `CallOwnedByTurnTeamOrOrg` |

## Negative controls and witnesses

`scripts/state-docs/probes/team-profile.mjs`:

| Scenario | Probe | Expected to break |
| --- | --- | --- |
| `connectors` | Open a team turn with its members' personal MCP servers, admitted once at open | `NoPersonCredential` |
| `connectors` | Let a person attach their own sign-in to a team profile | `NoPersonCredential` |
| `connectors` | Resolve the connector set once at turn start | `AttachedAtCall` |
| `connectors` | Move a chat to another team and start turns without checking its profile | `CallOwnedByTurnTeamOrOrg` |
| `model` | Read the model from the profile on every request | `ModelFixedPerTurn` |
| `connectors` | Witness: a call with an org-owned connector | `Witness` |
| `connectors` | Witness: a call in a turn started after the chat moved to T2 | `Witness` |
| `connectors` | Witness: a connector is detached while a turn runs | `Witness` |
