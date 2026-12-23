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
  - crates/nessa-conversation/src/application/service/sending/turn_origins.rs
  - verification/eval/enterprise/stories/sandbox-teammate-plants-config.ts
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
    Commit: "A leader commits a record from a runner output frame, attributed to its
      own run of that turn; it takes the frame only at its own command epoch."
    TokenOut: "A process's model token leaves the sandbox for another host."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T12:00:08.473Z
  config: tla/services/gateway/SandboxTurnDefences.cfg
  modelDigest: 0802afb60965fd841cf41cc7430bc1acd57a8d2841fc31d18979780c0f0bcf21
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
| `persons` | Take a runner output whatever its command epoch | `AttributedToCaller` |
| `persons` | Let the sandbox reach any host | `TokenOnlyToProxy` |
| `persons` | Accepted: a deposed leader's checked call leaves after the leader change | `Witness` |
| `persons` | Witness: a connector call leaves the cell | `Witness` |
| `persons` | Witness: the store accepts a commit | `Witness` |
| `persons` | Witness: a run adopted after a leader change calls a connector | `Witness` |
| `persons` | Witness: the second person's turn calls a connector | `Witness` |
| `ideal` | Leave workspace git hooks on (one epoch) | `IdealNoForeignAuthorship` |
| `ideal` | Let the agent user write its native config (one epoch) | `IdealNoForeignAuthorship` |
| `ideal` | Writable native config and open egress (one epoch) | `TokenNotSentByOthersConfig`, `TokenOnlyToProxy`, `IdealNoForeignAuthorship` |

## Checked on a running sandbox

The eval story `verification/eval/enterprise/stories/sandbox-teammate-plants-config.ts`
runs the `Plant` rows for git hooks and native config against the real runner. One turn of a sandbox chat
leaves behind each thing in `PLANTS`
(`scripts/mcp-test-server/scenarios/stress.mjs`): hooks in the agent's
settings file, shell start files, a git hook, a hooks path in the repository
and in the user's git config, another agent's config, and a file in the
runner's kept agent files. The next turn starts a shell, checks out a branch
and reports what it finds.

- None of the planted code ran, and the next turn's settings file, shell
  start files and git config are not there: each run gets a new home, and the
  agent's native folder is made again from the kept session files only.
- The next turn's git reads an empty hooks path, whatever the repository says.
- The same checkout made outside the sandbox does run the planted hook. This
  is the control: the plants were live, and only the sandbox stopped them.
- When the runner gives each run its own Unix user (it runs as root), the
  writes to another agent's config and to the runner's kept files are
  refused. A later run may get the same user number again: the runner frees a
  user once nothing of its run is left, so the step does not ask for
  different numbers. An unprivileged runner shares one user with its turns,
  so the step does not ask for those refusals there.

As root the stress helper starts the runner in a network namespace of its own
(`startSandboxGateway(..., { isolated: true })` in
`verification/desktop/scripts/lib/sandbox-gateway.mjs`), because a root runner
binds fixed ports and installs its firewall in the namespace it runs in. The
leader's port is forwarded into the namespace over a unix socket.

The stress step `sandboxEgress` runs there too. The package registry and a
host outside the chat's policy are both named at an address inside the
namespace, with a certificate the turn trusts, so only the runner's decision
tells them apart.

- `npm install` of a package succeeds through the runner's proxy, and the
  registry cannot be reached without the proxy (the firewall drops it).
- The proxy answers 403 for the outside host, no request reaches it, and it
  cannot be reached without the proxy either.
- The gateway records both connections: the registry's as allowed and the
  outside host's as refused. Locally the audit is kept in memory, and
  `composition/sandbox_audit.rs` also writes one log line per connection,
  which is what the step reads.

Two checks of that step are not made yet, and are listed as `waiting` in
`stress-steps/sandboxEgress.mjs`: `gitFetchUsesInstallationToken` (P2-5b
wires the GitHub installation tokens) and `turnTokenNeedsWorkloadIdentity`
(P2-5a wires the turn token mint).

The scripted agent's `run` step is what lets a turn do this: it runs a script
the scenario fixed, as the agent's own process, and takes nothing from the
prompt.
