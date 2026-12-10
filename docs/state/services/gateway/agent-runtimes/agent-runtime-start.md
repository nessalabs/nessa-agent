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
    Lease: The conversation holds its AccountGate lease.
    AdmitSpawn: HostRuntimes::admit at spawn, under the catalog read guard; start or
      refuse.
    EarlyAdmit: (forbidden order, used by a control) admit before the lease.
    LeaseThenSpawn: (forbidden order) spawn after the lease with the early answer.
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-10T05:17:47.224Z
  config: tla/services/gateway/RuntimeLaunchCross.cfg
  modelDigest: 83e88a40382c4eab5299a5fc9ac5310a4cbc8c86d767f0ab20fdf08047cf049d
  states: 1285
  held:
    - TypeOK
    - SpawnSatisfiesSnapshot
    - BlockNeverBypassed
    - SpawnHasCurrentEnv
    - SpawnRunsPin
    - StatusCurrent
    - Converges
  broke: []
  unchecked: []
---
# One conversation start across its owners

The lease is taken first and outside the catalog lock (contract N4); only
the check and the spawn run under the read guard. A block published after a
process started applies to the next spawn: a new session, a resume or a
respawn.

~~~mermaid card=handoff
sequenceDiagram
    participant C as Conversation
    participant G as AccountGate
    participant H as HostRuntimes
    participant E as HostEnvironment
    participant K as Catalog service
    C->>G: lease (account slot)
    G-->>C: lease held
    C->>H: admit(agent, purpose)
    H->>E: launch environment of current capture?
    E-->>H: ready (or wait: capture in flight)
    H->>K: take the read guard
    K-->>H: current snapshot
    H->>H: entry for current pin, same identity, in band, not blocked
    H-->>C: spawn with the canonical file and the captured env
    H->>K: drop the read guard once the spawn returns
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

Bounds: one agent, two copies (Y the pin target at version 2, X at 1..3), one
capture plus at most one Re-check, one publish, one pin change, one
conversation start. File replacement is page 2's model.
