---
id: gateway-agent-registry
title: "Which agents this gateway can run, snapshot by snapshot"
kind: statechart
status: proposed
parent: gateway
summary: "The agent registry is part of the catalog snapshot: the compiled
  agents plus the standard-acp agents the catalog lists. A standard agent is
  listed only while an admin has enabled it on this host for its current launch
  digest. Every publish (catalog change or enablement) is a new snapshot. A
  harness open and a turn's start take the catalog read guard, check the
  registry, then try the account lease without waiting; the guard is dropped
  once the spawn or start returns, and a running turn keeps the driver it
  started with."
sources:
  - crates/nessa-types/src/agents/agent_id.rs
  - crates/nessa-types/src/agents/registry.rs
  - crates/nessa-catalog/src/application/snapshot.rs
  - crates/nessa-server/src/composition/host_adapter.rs
  - crates/nessa-types/src/agents/vendors/mod.rs
  - crates/nessa-sdk/src/infrastructure/acp/vendors/mod.rs
  - crates/nessa-sdk/src/infrastructure/acp/vendors/fixture/mod.rs
  - crates/nessa-gateway/src/product/agents_describe.rs
  - crates/nessa-types/src/agents/launch.rs
  - crates/nessa-types/src/agents/standard.rs
  - crates/nessa-sdk/src/infrastructure/acp/vendors/standard/mod.rs
  - crates/nessa-server/src/composition/current_agent.rs
  - crates/nessa-conversation/src/application/service/parking.rs
sourceRevision: "12ecc19d2f8e39e6ada7c94ddcd73f33b4f99979"
model:
  spec: tla/services/gateway/AgentRegistrySwap.tla
  config: tla/services/gateway/AgentRegistrySwap.cfg
  steps:
    Init: Agent a is listed and enabled for digest 1; b is not in the catalog.
    AddAgent: A snapshot lists an agent it did not list before.
    Retire: A snapshot no longer lists an agent.
    ChangeDigest: A snapshot changes an agent's launch digest (program basename or
      arguments).
    Enable: An admin enables the agent on this host for its current digest.
    Create: A person creates a conversation on a listed agent.
    Open: The harness open takes the catalog read guard, checks the registry and
      builds its driver from the current snapshot.
    Spawned: The non-waiting account lease is held, the spawn returns and the read
      guard is dropped.
    LeaseBusy: The non-waiting account lease is refused; the open ends and the read
      guard is dropped.
    Close: The idle harness, with nothing keeping it busy, ends.
    Sweep: The periodic parking sweep looks at the harness again after a
      publish, a turn's end or the end of what kept it busy, and ends it when
      it is idle, not busy, and its launch is not the one offered now (lease
      ends revoked); a busy one is looked at again on the next sweep.
    BeginBusy: A background command starts or an app review waits on the idle
      harness.
    EndBusy: That command or review ends.
    Admit: The turn takes the catalog read guard and its agent is checked against
      the registry; an unlisted agent's turn is refused.
    Start: The non-waiting account lease is held, the turn starts and the read guard
      is dropped.
    StartLeaseBusy: The non-waiting account lease is refused; the turn does not
      start and the read guard is dropped.
    Finish: The turn ends; the harness is idle and the next sweep looks at it.
diagramLinks: {}
modelCheck:
  sourceRevision: "12ecc19d2f8e39e6ada7c94ddcd73f33b4f99979"
  checker: tlc-1.7.4
  date: 2026-12-11T18:57:42.856Z
  config: tla/services/gateway/AgentRegistrySwap.cfg
  modelDigest: d9c0fc23c06260c51b2bac9406bfe1b5506d76ee6b9a830fff868df5ac99e15b
  states: 599
  held:
    - TypeOK
    - NoOpenForUnlisted
    - RetiredGetsNothingNew
    - LiveTurnKeepsItsDriver
    - GuardOnlyAroundSpawn
    - SweptHarnessIsOffered
  broke: []
  unchecked: []
---
# Which agents this gateway can run, snapshot by snapshot

The registry answers one question: which agents can this gateway run now,
and with which driver. It is a member of `CatalogSnapshot`, built and
validated with models, prices and runtime rules in one publish
([contract C6](https://github.com/nessalabs/nessa-agent/issues/2109)).
Compiled agents (Claude, Codex, OpenCode, Kiro, Antigravity) are in every
snapshot. Standard-acp agents come from the catalog's `agents.json`; each is
listed only while this host's enablement (written by `agents.setEnabled`,
Cedar `runtime.manage`, [contract C7](https://github.com/nessalabs/nessa-agent/issues/2109))
matches its current launch digest.

```mermaid card=lifecycle title="Registry in the catalog snapshot (owner: catalog service)"
stateDiagram-v2
    [*] --> Live: start [baseline + override + enablements]
    Live --> Live: publish [merged snapshot valid] / new SnapshotId (add, retire, digest change)
    Live --> Live: agents.setEnabled [Cedar runtime.manage permits] / audit, new SnapshotId
    Live --> Live: publish refused [entry invalid] / keep snapshot, audit
    class Live working
```

### One snapshot per answer

Each request takes one `Arc<CatalogSnapshot>` and answers every view from it
(`agents.describe`, `agents.list`, `GET /onboarding/described`, the thread
tool schema) with its `SnapshotId`. After a publish the gateway sends
`agents.listed`. A client drops an answer whose `SnapshotId` is older than
one it holds. (Checked by test, not by the model: a single reader taking one
value is not an interleaving.)

### Enablement follows the digest

The launch digest is sha256 over the entry's program basename and arguments.
A snapshot that changes either takes the agent out of the listing until an
admin enables the new digest. A harness already open keeps the program it
started; the next open uses the current, enabled digest.

## A conversation's harness and turns

```mermaid card=lifecycle title="Harness and turn against the registry (owner: conversation service)"
stateDiagram-v2
    [*] --> Closed: create [agent listed now]
    Closed --> Opening: open [agent listed now] / take read guard, build driver from this snapshot
    Closed --> Refused: open [agent not listed] / agent_unavailable
    Opening --> Idle: lease held, spawn returns / drop read guard
    Opening --> Closed: lease busy / drop read guard
    Idle --> Admitted: turn [its launch offered now] / take read guard
    Idle --> Refused: turn [its launch not offered] / agent_unavailable
    Admitted --> Running: lease held, start returns / drop read guard
    Admitted --> Idle: lease busy / drop read guard
    Idle --> Closed: idle timeout
    Idle --> Closed: sweep [its launch not offered, not busy] / end, lease revoked
    Running --> Idle: turn ends
    Refused --> Closed: person sees the reason
    class Closed waiting
    class Opening working
    class Idle waiting
    class Admitted working
    class Running working
    class Refused refused
```

### Open and start check the registry under the read guard

Admission has one shape (contract N4, as built in HOSTRT-022). A synchronous
catalog read guard is taken in `ExecutableUse::admit()`, the registry (and,
for a spawn, `HostRuntimes`) is checked against the current snapshot, the
`AccountGate` lease is tried without waiting, and the harness is spawned or
the turn started; the guard is dropped as soon as that returns. An unlisted
agent is refused `agent_unavailable` before any lease is taken. A busy lease
ends the attempt and drops the guard, so a publish never waits on a lease.
A publish takes the write guard, so it lands before or after a check and its
start, never between (controls `OpenChecksRegistry`, `GuardedStart`). The guard is never kept
by the running process (control `DropGuardAfterSpawn`), so a publish can
complete while an agent runs. Ending idle harnesses of an unlisted agent is
later cleanup that admission does not rely on (control
`AdmitChecksRegistry`).

### A running turn keeps its driver

A publish never reaches into a running turn (control `HoldDriver`). When the
turn ends, the harness stays warm only if its agent is still listed.

As built in P2a, a turn on a warm harness is checked by
`ExecutableUse::check_turn`, which takes the read guard and checks the
registry right before `session/prompt` is sent; an unlisted agent's turn is
refused there with `agent_unavailable`. That refusal is typed end to end
(P2b part 2a): `ExecutableUseError::agent_unavailable` becomes
`AgentError::AgentUnavailable` at the spawn admission, the session check and
the turn check, and the conversation code `agent_unavailable`. An opening
refused that way fails its attachment with `AttachmentFailureCode::AgentUnavailable`
(startup failure `agent_unavailable` on the wire), so later commands on that
conversation answer `agent_unavailable` too. Which refusal a create or open
gets is decided by the catalog-owning source, never by the conversation
service: `CurrentAgentResolver::resolve` refuses an agent the snapshot it read
does not list, and a listed catalog agent whose program is not installed, with
`agent_unavailable`; `ConversationAgentSource::unresolved` answers
`agent_not_configured` only for a compiled agent the snapshot lists. Session
deletion keeps its untyped refusal until standard session erasure (P2b part 2b). One
catalog-listing use wraps every agent's program in composition
(`listed_program_use`, `direct_program_use`): it checks the registry under
the same read guard that is held until the spawn returns, or leaves the check
to a host-resolved program that already makes it under its own guard, so an
open never takes two read guards at once. The turn start holds no account lease of
its own: the harness's process lease already covers it, so `Start` and
`StartLeaseBusy` describe the spawn of a fresh harness. A warm harness keeps the
launch it was opened for. Once that launch is not offered (the agent retired,
disabled, or enabled for a new digest), it refuses every turn, and the
conversation service's parking sweep, which looks at every live conversation
every few seconds, ends it once it is idle with no app review waiting and no
background command running (`AgentProvider::offered`, read from the current
snapshot without waiting; the turn check stays the fence), watched or not and
whether or not its agent can resume its session; its lease ends `revoked`. The next message opens the conversation on the
launch enabled then (`SweptHarnessIsOffered`, control `SweepEndsStale`).

As built in P2b, a standard agent's provider is built per open from the
snapshot's entry: the resolver reads the entry and its enablement, resolves
the program through `HostRuntimes` (an eval build may place a stand-in under
its control folder), and builds the `standard` driver with the recorded model
and limits, Ask only. The launch digest it was built from travels with the
program's use, so open and every turn check the snapshot's enabled digest
against it: a harness built for an earlier launch refuses every turn, even
after an admin enables the new launch, and the next open builds the new one.
This is stricter than the model, where a harness only keeps its driver.

`HostRuntimes` starts looking for an agent's program when a publish first
lists it, so an agent enabled after start is found like one listed at start.
Its admission refuses a pinned program for a catalog agent (`invalid`),
under the same catalog admission as the spawn, so no pin, old or new, ever
runs in place of the program the entry names; the gateway also refuses to
store such a pin.

The eval stand-in is not chosen by `HostRuntimes`: the eval world's folder is
temporary, which the host probe refuses, so the stand-in plays the part the
fixed mock path plays for compiled agents. The digest check is the same
wrapper either way. An agent a publish adds gets its `default` account row
the first time anything reads accounts for it (a launch's admission or
`agents.accounts.list`), by the same idempotent seed the gateway start runs
for every listed agent.

## Rules

| Rule | Kind | Meaning |
|---|---|---|
| NoOpenForUnlisted | invariant | No harness opens for an agent that is not in the current snapshot or not enabled for its current digest. |
| RetiredGetsNothingNew | invariant | No turn starts for such an agent. |
| LiveTurnKeepsItsDriver | invariant | A running turn's driver is the one its harness opened with, through any publish. |
| GuardOnlyAroundSpawn | invariant | The catalog read guard is held only while an open or a start is being admitted, so a publish can complete while an admitted process runs. |

