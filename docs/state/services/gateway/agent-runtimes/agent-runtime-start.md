---
id: gateway-agent-runtime-start
title: One conversation start across its owners
kind: statechart
status: proposed
summary: "A conversation start meets four owners: HostEnvironment, the catalog
  service, the pin store and HostRuntimes. It takes the AccountGate lease, then
  HostRuntimes::admit at spawn under a synchronous catalog read guard that a
  publish's write guard excludes, so a block published before the spawn is never
  bypassed, the spawn has the current capture's environment, and the status
  converges after every input."
parent: gateway-host-agent-runtimes
sources:
  - crates/nessa-gateway/src/agents/application/accounts/admission.rs
  - crates/nessa-sdk/src/infrastructure/acp/sessions/binding.rs
  - crates/nessa-server/src/composition/host_adapter.rs
sourceRevision: "602275e3e5062e8ddfb91d2f9aec63e611bc9425"
diagramLinks: {}
model:
  spec: tla/services/gateway/RuntimeLaunchCross.tla
  config: tla/services/gateway/RuntimeLaunchCross.cfg
  steps:
    Init: The gateway starts; a capture is in flight; snapshot 1; no pin.
    CaptureFinish: HostEnvironment's capture lands; generation + 1.
    Recheck: Re-check kills the capture and starts a new one; generation + 1.
    Publish: An override raises the minimum to 2 and blocks version 3; SnapshotId +
      1, generation + 1.
    SetPin: agents.setExecutablePath pins copy Y; generation + 1.
    ProbeStart: HostRuntimes asks the current program for its version.
    ProbeFinish: An answer of the current generation becomes the published status.
    AdmitSpawn: Under the catalog read guard, HostRuntimes::admit, the AccountGate
      lease without waiting, then the spawn; or refuse.
    LeaseGranted: (control) a lease that waited for a logout while the guard was held.
    EarlyAdmit: (forbidden order, used by a control) admit before the lease.
    LeaseThenSpawn: (forbidden order) spawn after the lease with the early answer.
modelCheck:
  sourceRevision: "602275e3e5062e8ddfb91d2f9aec63e611bc9425"
  checker: tlc-1.7.4
  date: 2026-12-10T10:08:36.847Z
  config: tla/services/gateway/RuntimeLaunchCross.cfg
  modelDigest: d88332c3d47f5ab8757f2764763c1ff8cf098139e686b4e6f3ddf69878535b1f
  states: 985
  held:
    - TypeOK
    - SpawnSatisfiesSnapshot
    - BlockNeverBypassed
    - SpawnHasCurrentEnv
    - SpawnRunsPin
    - StatusCurrent
    - GuardNeverWaits
    - Converges
    - PublishLands
  broke: []
  unchecked: []
---
# One conversation start across its owners

As built, one synchronous step runs under the catalog read guard: the
HostRuntimes check, the AccountGate lease, and the spawn; the guard is dropped
when the spawn returns. The lease never waits: `AccountGate::admit` takes a
short mutex and a record write and refuses (`account_unavailable`) when a
logout or removal holds the account, so a publish never waits behind a lease
(`GuardNeverWaits`, `PublishLands`). This replaces contract N4's lease-first
order. A block published after a process started applies to the next spawn: a
new session, a resume or a respawn.

~~~mermaid card=handoff
sequenceDiagram
    participant C as Conversation
    participant G as AccountGate
    participant H as HostRuntimes
    participant E as HostEnvironment
    participant K as Catalog service
    C->>K: take the read guard
    K-->>C: current snapshot
    C->>H: admit(agent, snapshot)
    H->>E: launch environment of current capture?
    E-->>H: ready (or refuse: capture in flight)
    H->>H: entry for current pin, same identity, in band, not blocked
    H-->>C: the checked file
    C->>G: lease (account slot), never waits
    G-->>C: lease held, or refused
    C->>C: spawn
    C->>K: drop the read guard once the spawn returns
    Note over K: a publish takes the write guard, waits only for spawns in progress, then bumps every agent's generation
~~~

| Rule | Invariant |
| --- | --- |
| HOSTRT-022 A spawned process's version satisfies the minimum of the snapshot current at spawn | `SpawnSatisfiesSnapshot` |
| HOSTRT-023 A blocking override published before the spawn is never bypassed | `BlockNeverBypassed` |
| HOSTRT-017 A spawn has the current capture's environment | `SpawnHasCurrentEnv` |
| HOSTRT-003 A spawn runs the file the pin named at spawn | `SpawnRunsPin` |
| HOSTRT-024 A published status is the one the current inputs give | `StatusCurrent` |
| HOSTRT-005 The status converges after every input | `Converges` (liveness) |
| HOSTRT-022 The read guard is never held while a lease waits | `GuardNeverWaits` |
| HOSTRT-022 A publish always lands | `PublishLands` (liveness) |

Bounds: one agent, two copies (Y the pin target at version 2, X at 1..3), one
capture plus at most one Re-check, one publish, one pin change, one
conversation start (whose lease may be refused). File replacement is page 2's model.
