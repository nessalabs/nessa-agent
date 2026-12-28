---
id: gateway-sandbox-egress-refresh
title: "A sandboxed turn starts behind the allow set its chat reaches now"
kind: statechart
status: proposed
parent: gateway
summary: "The hosts a team chat's sandbox may reach follow the chat's bound
  profile and that profile's GitHub App connectors. Those can move while the
  sandbox is awake. When a turn is bound to its run, the run table holds the
  turn's input until the allow set was derived again and sent on the runner's
  connection, so the turn never starts behind an older reading. A derivation is
  numbered on its connection and an older one never replaces a newer one."
sources:
  - docs/state/tla/services/gateway/SandboxEgressRefresh.tla
  - crates/nessa-sandbox/src/domain/runs.rs
  - crates/nessa-sandbox/src/application/egress_policy.rs
  - crates/nessa-sandbox-host/src/sandbox_runner/hub.rs
  - crates/nessa-sandbox-host/src/sandbox_runner/runs.rs
  - crates/nessa-conversation/src/application/service/sharing/team_connector_use.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/SandboxEgressRefresh.tla
  config: tla/services/gateway/SandboxEgressRefresh.cfg
  steps:
    Change: "The chat's profile is bound or changed, or a GitHub App connector is
      attached to or taken off that profile."
    Bind: "A turn is bound to the run. The run table owes it a derivation and holds
      its input."
    Skip: "The connection's policy came from what a derivation would read now:
      nothing is derived or sent and the turn may send."
    Ask: "The gateway starts the owed derivation: it takes the connection's next
      revision and reads what the chat reaches now."
    Land: "The derivation lands: on its own connection and newer than its policy it
      is sent, and the turn that asked for it may send; one not sent is asked
      again."
    SendInput: "The turn's input goes to the runner, behind the policy on the same
      connection."
    Drop: "The runner's connection drops."
    Adopt: "The runner is adopted on a new connection that starts with admission's
      policy or with none; the bound turn's input waits for a refresh on it."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-06T20:43:00.804Z
  config: tla/services/gateway/SandboxEgressRefresh.cfg
  modelDigest: 53054956d424510d6d8acfa7ad29f1fd8eeae0c98329c51b21582f87f8d4b929
  states: 690
  held:
    - TypeOK
    - InputAfterItsPolicy
    - PolicyNeverGoesBack
    - Witness
  broke: []
  unchecked: []
---
# A sandboxed turn starts behind the allow set its chat reaches now

The runner in a team chat's sandbox lets a turn connect only to the hosts of
the last `egressPolicy` the leader sent, and asks the leader for a git
credential only for that policy's git hosts. The leader derives the policy
for the chat: the fixed package registries, plus the host of each GitHub App
connector attached to the chat's bound profile
([contracts §11.2](../../../design/logical-gateway/enterprise-contracts.md)).

The policy is derived when the runner is admitted. That is too early for
most chats. A new team chat wakes its sandbox when it is created, and its
profile is bound a moment later. A person can also change the profile, and an
admin can attach or take off a connector, while the sandbox stays awake.

```mermaid
sequenceDiagram
  participant C as Conversation
  participant T as Leader run table
  participant G as Gateway
  participant H as Runner hub
  participant R as Runner
  C->>T: a turn is bound to the run
  T->>G: refresh owed for this turn
  Note over T: the turn's input is held
  G->>H: derive the allow set if the chat's hosts moved
  H->>R: egressPolicy with the next revision
  H-->>G: sent
  G->>T: refreshed for this turn
  T->>R: the turn's input
```

Who owns each fact:

- **The conversation service** owns what a chat reaches. A chat with no
  usable profile reaches no git host; that is an answer, not a failure, so a
  sandbox can wake before its chat's profile is bound.
- **The runner hub** owns the policy on a connection and its revision. A
  derivation takes the next revision before it reads, and is sent only on the
  connection it was started for and only if no newer one was sent first.
- **The run table** owns when a turn's input may go. Binding a turn makes a
  refresh owed for that turn. The input waits until the gateway says that
  refresh was sent, and a refresh that could not be sent is asked again on
  the next tick. Input and policy travel on the same connection in order, so
  the runner has the policy before the turn's first byte. The hold belongs
  to one connection: a refresh is asked for the connection the table is
  adopted on and releases the input only if the table is still adopted on
  it. When the runner is adopted again, on any connection, a bound turn owes
  a refresh there before its input is sent again, because a replacement
  connection can start with nothing allowed (its admission was overtaken by
  a newer derivation) and the hub repairs that on its own time.

The hub derives only when a derivation would read something else than the
connection's policy was derived from. A reading is every candidate host with
the policy's answer for it (allowed or forbidden, and by which policies), so
it moves when the profile, a connector, the chat's owner or the policy
itself moves. A reading records nothing and allows nothing; every derivation
records one decision per host, and most turns change nothing.

A background task has no turn bound to it. Its launch is what waits: the
table keeps a task queued until the refresh for the connection it is
adopted on was sent, so a task that clones from a connector's host starts
behind a policy that names it. In the model a task is a turn whose input is
its launch.

Stand-in channels do not wait for the refresh, as they do not wait for a
token to be revoked ([sandbox-mcp-channels](sandbox-mcp-channels.md)): they
carry answers to the agent that is already running.

When the policy cannot be decided, the hub sends an empty one and the turn
goes on with nothing allowed. A turn is not held for a policy store that is
down.

Rules the model checks:

- `InputAfterItsPolicy`: a turn's input reaches the runner only under a
  policy derived at or after the moment that turn was bound.
- `PolicyNeverGoesBack`: on one connection the policy is never replaced by an
  older reading.

## Checked in code

- `crates/nessa-sandbox/tests/run_table.rs`: a bound turn's input waits for
  its refresh, a refresh for an earlier turn does not release a later one, a
  failed refresh is asked again on the next tick, a task is launched only
  after its refresh, and a refresh answered
  for a replaced connection releases nothing while a new adoption makes even
  a released turn wait again.
- `crates/nessa-sandbox-host/tests/sandbox_runner/hub.rs`: a chat whose hosts
  moved gets a new policy with a higher revision, one whose hosts did not
  move is not derived again, and a refresh that names a replaced connection
  is not answered by its successor.
- `crates/nessa-conversation`: a team chat with no bound profile has no git
  hosts.
- Stress step `sandboxEgress`: a team chat starts in a sandbox, its profile
  is bound after the wake, and a later turn fetches the organization's
  repository with an installation token.

## Negative controls

| Probe | Expected to break |
| --- | --- |
| Send a turn's input without waiting for its refresh | `InputAfterItsPolicy` |
| Let any landed refresh release the turn that waits | `InputAfterItsPolicy` |
| Send a derivation whatever revision the connection holds | `PolicyNeverGoesBack` |
| Send a derivation started for an earlier connection | `PolicyNeverGoesBack` |
| Keep a turn released when its runner is adopted on a new connection | `InputAfterItsPolicy` |
| Skip a refresh by comparing less than a derivation reads | `InputAfterItsPolicy` |
| Witness: a second turn's input is sent | `Witness` |
| Witness: a refresh is asked again after a dropped connection | `Witness` |

## Adversary actions

Each row is an action of the model that the design text gives an adversary
or a fault, the defence that stops it, and the negative control that removes
that defence and must break the named rule.
`scripts/state-docs/adversary-actions.test.mjs` checks that each action and
defence is in the model and that the control removes the defence.

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Change`: what the chat reaches moves after the sandbox woke | `HoldInput` | Send a turn's input without waiting for its refresh | `InputAfterItsPolicy` |
| `Bind`: a new turn is bound while an earlier turn's refresh is on its way | `ForItsTurn` | Let any landed refresh release the turn that waits | `InputAfterItsPolicy` |
| `Land`: two derivations land out of order | `DropStale` | Send a derivation whatever revision the connection holds | `PolicyNeverGoesBack` |
| `Drop`: a derivation lands after its connection was replaced | `OwnConnection` | Send a derivation started for an earlier connection | `PolicyNeverGoesBack` |
| `Change`: the policy's answer changes while the hosts stay the same | `CompareAll` | Skip a refresh by comparing less than a derivation reads | `InputAfterItsPolicy` |
| `Adopt`: a replacement connection starts with nothing allowed while the turn's input is sent again | `Rearm` | Keep a turn released when its runner is adopted on a new connection | `InputAfterItsPolicy` |

## What the model leaves out

What the allow set holds and how each host is decided and recorded (Cedar
`sandbox.egress`, contracts §11.2). The command epoch and the run's other
holds ([sandbox-runs](sandbox-runs.md), turn tokens). A task
already running when its connection is replaced: its process is not held
while the hub repairs the new connection's policy.
