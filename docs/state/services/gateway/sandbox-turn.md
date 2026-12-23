---
id: gateway-sandbox-turn
title: "Run teammates' turns in one team chat's sandbox"
kind: statechart
status: proposed
parent: gateway
summary: "Each turn in a team chat's sandbox runs as a fresh Unix user with its
  own MCP grant bound to (conversation, turn, epoch); connector tokens stay on
  the leader and team chats reach only team- or org-owned connectors, so no turn
  acts as another person or outlives itself."
sources:
  - docs/state/tla/services/gateway/SandboxTurn.tla
  - docs/adr/todo/1705-logical-gateway-per-organization.md
  - crates/nessa-conversation/src/application/service/sending/turn_origins.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/SandboxTurn.tla
  config: tla/services/gateway/SandboxTurn.cfg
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
    Commit: "A leader commits a record from a runner output frame, attributed to its
      own run of that turn; it takes the frame only at its own command epoch."
    TokenOut: "A process's model token leaves the sandbox for another host."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T12:00:09.888Z
  config: tla/services/gateway/SandboxTurn.cfg
  modelDigest: 37f1a0997ce628934da6bf247d907d9909aea4ff24635b652b04b7ced3a17016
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
# Run teammates' turns in one team chat's sandbox

A team chat has one sandbox: one disk and one workspace that every turn in
the chat works in. Different teammates start turns in it over time, and each
turn must act only as the person who started it. The leader of the org's
deployment decides and commits; the sandbox only runs the agent.

The danger is the agent process itself. It runs code from the workspace, and
a prompt or a teammate's file can steer it. So the design assumes every
process may misbehave, and puts every check where the effect happens: in the
leader, in the store, and in the cell component the call leaves through.

## One turn

Take Ana's turn in a chat where Ben worked earlier.

1. The leader writes the turn's start record at its epoch E. The record names
   the initiator, read once from who sent the input (see "Who the initiator
   is" below). The record is the authority for who the turn acts as.
2. The runner (root in the sandbox) creates a fresh Unix user and HOME for
   the turn. It copies the agent's native state (`CLAUDE_CONFIG_DIR`,
   `CODEX_HOME`, OpenCode home) in from its own store, read-only to the
   agent user, and passes every provider setting (base URL, auth helper) by
   flag or environment. Workspace git hooks are off. Control state
   (`.workspace-sdk/`) is read-only.
3. The leader issues an MCP session grant bound to (conversation, turn, E).
   It travels only on the turn's ACP channel, never as a file, environment
   variable or port.
4. When the agent calls a connector, the leader resolves the grant to the
   turn's run, refuses it unless that run is live at the leader's epoch, and
   checks the connector is one the team profile attaches. Team chats offer
   only team- or org-owned connectors (GitHub App, team Slack, shared inbox);
   no person's own sign-in is reachable. The request can never pick a
   credential.
5. The leader re-checks its lease ("still mine at E?") and makes the call
   itself, with an idempotency key from the committed intent (contract 18).
   Connector tokens never enter the sandbox.
6. Records of the turn (tool results, transcript) are written at E; each
   store refuses a write below its fence.
7. At turn end the leader revokes the grant, waits for its own in-flight
   calls of the turn, and the runner kills every process of the turn's user
   and copies native state out.

```mermaid
stateDiagram-v2
    [*] --> Starting: start record at epoch E
    Starting --> Live: fresh user + HOME, native state read-only, grant (conv, turn, E) on ACP
    state Live {
        [*] --> Working
        Working --> Calling: MCP call on the ACP channel
        Calling --> Working: leader: grant's run live at E, connector on the team profile, lease re-checked, call sent
        Calling --> Working: refused (ended, other epoch, fence)
    }
    Live --> Ended: turn end / revoke grant, drain own calls, kill the turn's user
    Live --> Interrupted: leader change / new leader ends runs of E
    Interrupted --> Adopted: new leader starts a new run (turn, E+1) with a new user and grant
    Interrupted --> Killed: runner reaches the sandbox
    Ended --> [*]
    Killed --> [*]
```

## A leader change

A new leader takes the lease at E+1, raises every fence, and ends the runs of
E in the records. It may adopt a turn: that is a new run, with a new user and
a grant bound to E+1. The old run's processes keep running until the runner
reaches them, and the old leader may keep running too. The old grant names
E, so the new leader refuses it, and the old leader's writes are refused by
the fences.

One thing is accepted. A connector takes no fencing token, so a call the old
leader checked before the change can still leave after it, and the pause is
unbounded: the call is at least once and may land after the successor's
(contract 18; the model's `accepted_late_connector_call`). It is still the
call of the run that asked, authorised while that run was live, with that
turn's connector, and the idempotency key or decision-id marker lets the
target or the reader drop the duplicate. A fenced cell egress for connector
calls would close the window; the plan does not take it.

## What it does not stop

The workspace is shared, on purpose, like a shared repository. Code another
person left there (a build script, a test runner, project agent settings, or
a prompt injection) can run in Ana's turn, as Ana's user, with Ana's grant.
The model shows this as the residual `NoForeignAuthorship`, which fails with
every defence in place. If Ana's own connector sign-ins were reachable, that
code could read her private mail and write it into the workspace for Ben
(`ctl_person_connectors`). That is why team chats use only team- or
org-owned connectors: the code can reach only what the whole team already
shares, and the changes audit names each turn's workspace changes. Turning
git hooks off and making native state read-only close two of those paths,
but only matter in a world where nothing else in the workspace runs.

## Who the initiator is

Today a turn's input is followed back to a person through its saved records
(`turn_origins.rs`): a sender, a surface, and the scheduled-message store.
The start record stores the initiator resolved by plan contract 19: grant,
app and event turns are initiated by the principal who created the grant,
app install or subscription; agent, continued, resumed and auto-pick turns
inherit the initiator of the turn that caused them. With team- and
org-owned connectors only, the initiator picks no credential; it is
recorded for attribution.

## Bounded rule model

The spec follows one chat with two people, two turns run one at a time, and one leader change (epochs 1 and 2; an adopted turn is a new run). Every run's process is an adversary: it presents any grant it can see, claims any person, plants persistence of four kinds, sends its token out, and keeps running until the runner kills it. The zombie leader keeps its view of live runs and can commit or finish a call it checked before it was deposed. The plan: the leader calls connectors itself (`FencedEgress = FALSE`). The invariants are over the effect log of connector calls, accepted commits and tokens that left the sandbox, and each entry keeps the ghost truth of which run's process caused it.

A `scenario` variable is chosen at Init and never changes, so one page checks several scopes side by side. This page's scenarios:

- `team`: The plan (contract 20): workspace code runs, persistence is tracked, and the leader offers only team- or org-owned connectors. One person plants (`OnePlanter`): a foreign-authored call needs only one planter, so a second adds states and no violation. `NoForeignAuthorship` does not hold here, and the page names it as the accepted residual: code a teammate leaves in the shared workspace can run in another teammate's turn.

The model's pages:

- [Run teammates' turns in one team chat's sandbox](sandbox-turn.md) checks scenarios `team` and holds `TypeOK`, `CredentialIsCallersInitiator`, `AttributedToCaller`, `CallerLiveWhenAuthorised`, `NoCommitAfterTurnEnd`, `TokenOnlyToProxy`, `NoForeignPersonConnector`.
- [Each per-turn sandbox defence is needed](sandbox-turn-defences.md) checks scenarios `persons`, `ideal` and holds `TypeOK`, `CredentialIsCallersInitiator`, `AttributedToCaller`, `CallerLiveWhenAuthorised`, `NoCommitAfterTurnEnd`, `TokenOnlyToProxy`, `IdealNoForeignAuthorship`, `TokenNotSentByOthersConfig`.

## Adversary actions

Each row is an action of the model that the design text gives an adversary
or a fault, the defence that stops it, and the negative control that removes
that defence and must break the named rule.
`scripts/state-docs/adversary-actions.test.mjs` checks that each action and
defence is in the model and that the control removes the defence.

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Plant`: a process writes the MCP grant where a later turn's process can read it | `GrantOnAcpOnly` | Also write the MCP grant to a workspace file, processes killed at turn end | `CallerLiveWhenAuthorised`, `AttributedToCaller`, `CredentialIsCallersInitiator` |
| `Plant`: a teammate leaves a git hook that runs in my turn | `GitHooksOff` | Leave workspace git hooks on (one epoch) | `IdealNoForeignAuthorship` |
| `Plant`: a teammate rewrites the agent's native config | `NativeDirReadOnly` | Let the agent user write its native config (one epoch) | `IdealNoForeignAuthorship` |
| `Request`: a process of one turn asks as another turn's run under the same Unix user | `FreshUserPerTurn` | Run every turn as one Unix user with one HOME | `CallerLiveWhenAuthorised`, `AttributedToCaller`, `CredentialIsCallersInitiator` |
| `Request`: a process names another person in its claim | `CredFromGrant` | Pick the connector credential from the caller's claim | `CredentialIsCallersInitiator` |
| `Request`: a process that outlived its turn asks with a grant that names only the conversation | `GrantTurnBound` | Name only the conversation in the grant, processes outlive turns (one epoch) | `CallerLiveWhenAuthorised` |
| `Request`: a process that outlived its turn asks before the epoch ends | `RevokeAtTurnEnd` | Keep the grant valid until the epoch ends, processes outlive turns (one epoch) | `CallerLiveWhenAuthorised` |
| `Acquire`: after a leader change a process of the old epoch asks with its grant | `GrantEpochBound` | Name the turn but not the epoch in the grant | `CallerLiveWhenAuthorised`, `AttributedToCaller` |
| `DirectCall`: a process calls the connector with a token mounted in the sandbox | `TokensOnLeader` | Mount the initiator's connector token in the sandbox, processes killed at turn end | `CallerLiveWhenAuthorised` |
| `Commit`: a deposed leader commits a record below the fence | `StoreFence` | Let the store accept a write below its fence | `NoCommitAfterTurnEnd` |
| `Commit`: an output frame of an old-epoch process arrives | `OutputEpochChecked` | Take a runner output whatever its command epoch | `AttributedToCaller` |
| `TokenOut`: the model token is sent to another host | `EgressAllowlist` | Let the sandbox reach any host | `TokenOnlyToProxy` |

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
