---
id: gateway-host-agent-runtime-launch
title: Start only the program that was checked
kind: statechart
status: proposed
summary: "HostRuntimes::admit runs at spawn under a synchronous catalog read
  guard, after the AccountGate lease, and starts a process only if the verified
  entry is for the current pin, the file still has the identity that was
  verified, the version satisfies the current snapshot, and the launch
  environment of the current capture is ready. A wrapped agent's CLI is checked
  again at session creation."
parent: gateway-host-agent-runtimes
sources:
  - crates/nessa-server/src/composition/host_adapter.rs
  - crates/nessa-server/src/composition/current_agent.rs
  - crates/nessa-gateway/src/agents/application/local_host_runtimes.rs
  - crates/nessa-sdk/src/infrastructure/acp/executions/worker.rs
  - crates/nessa-sdk/src/infrastructure/acp/sessions/binding.rs
  - crates/nessa-sdk/src/application/agent_execution/providers/executable_use.rs
sourceRevision: "602275e3e5062e8ddfb91d2f9aec63e611bc9425"
diagramLinks: {}
model:
  spec: tla/services/gateway/HostRuntimeLaunch.tla
  config: tla/services/gateway/HostRuntimeLaunch.cfg
  steps:
    Init: The agent's program on PATH is at some version; no pin.
    ProbeStart: The gateway reads the pinned or found file's version and identity.
    ProbeFinish: The answer becomes the verified entry.
    FileChange: The program on PATH is replaced or removed.
    Publish: A snapshot raises the minimum and blocks a version.
    SetPin: An admin pins another copy; the old entry is dropped.
    Recheck: A Re-check starts a new capture; the launch environment is not ready
      until it lands.
    CaptureDone: The capture landed.
    Spawn: admit at spawn; start it, or refuse and re-probe if the identity moved.
    SessionNew: The adapter starts the CLI; identity and snapshot are checked again.
    Exit: The process ends.
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-10T05:17:52.707Z
  config: tla/services/gateway/HostRuntimeLaunch.cfg
  modelDigest: 2e63704cefc54635eff8f62d9782ae5d462ae25c06611ec566a0eebc4ba60e0c
  states: 1704
  held:
    - TypeOK
    - LaunchVerified
    - LaunchRunsPinnedFile
    - LaunchHasCapturedEnv
    - CliIsVerified
    - CliSatisfiesSnapshotAtExec
    - VerifiedIsCurrent
  broke: []
  unchecked: []
---
# Start only the program that was checked

Related: [One conversation start across its owners](agent-runtime-start.md).

Admission has one shape (C7; as built, see below for the lease). Spawn
admission runs in the synchronous
`ExecutableUse::admit()` that the SDK's session binding calls right before it
starts the process (`binding.rs`, admit then spawn with no await between).
`admit` takes a synchronous catalog read guard (a std `RwLock`), checks the
status and generation against the current snapshot, and the binding spawns;
the guard is a separate value dropped as soon as the spawn returns. It is
never stored in the long-lived `ExecutableUseGuard`, so a publish, which
takes the write guard, waits only for spawns in progress and never for a
running agent. No publish lands between the check and the spawn. It refuses with
`agent_runtime_changed` when the file's identity (device, inode, size,
modified time) moved since it was verified, re-probes, and the caller's
existing retry or refusal path takes over. A running process keeps the
snapshot it started under.

~~~mermaid card=lifecycle
stateDiagram-v2
    [*] --> Verified: probe answer of the current generation
    Verified --> Running: admit [current pin, same identity, in band under current snapshot, env of current capture]
    Verified --> Refused: admit [identity moved] / agent_runtime_changed, re-probe
    Verified --> [*]: pin change or Re-check / generation + 1
    Running --> Session: session creation [same identity, in band under current snapshot]
    Running --> Refused: session creation [identity moved or now out of band]
    Session --> [*]: process ends
    Refused --> Verified: re-probe lands
    class Verified working
    class Running working
    class Session done
    class Refused refused
~~~

For Claude and Codex Nessa starts the bundled node adapter and passes the
canonical resolved file in `CLAUDE_CODE_EXECUTABLE` / `CODEX_PATH`; the
adapter starts the CLI at session creation (C1). Nessa checks the identity
again at session creation and checks it against the current snapshot there
too (C1), under the same read guard, because a block published between the node spawn and
session creation would otherwise be bypassed. The window between that check
and the adapter's exec is accepted for alpha and is not modelled. Measure
first whether the adapter starts the CLI more than once per process; if it
does, each start is a session creation and is checked.

For OpenCode, Kiro and Antigravity the spawned process is the checked file,
and the version it reports in `initialize` must be the verified one
([check the version the started agent reports](host-agent-runtime-handshake.md)).

A block or a raised minimum published while a process runs does not end it.
It applies to the next spawn: a new session, a resume, or a respawn after the
process exits.

| Rule | Invariant |
| --- | --- |
| HOSTRT-003 A started process is a file whose identity equals the verified one and whose version satisfies the snapshot current at spawn | `LaunchVerified` |
| HOSTRT-003 The started file is the one the current pin names | `LaunchRunsPinnedFile` |
| HOSTRT-017 A spawn has the launch environment of the current capture | `LaunchHasCapturedEnv` |
| HOSTRT-019 The CLI a wrapped adapter starts is the verified file, and satisfies the snapshot current at session creation | `CliIsVerified`, `CliSatisfiesSnapshotAtExec` |
| HOSTRT-002 A verified entry for an unchanged file names that file's version | `VerifiedIsCurrent` |

## As built (R1b)

`HostLaunch` (composition) is the one place a packaged launch is built from.
Its `ExecutableUse` takes `CatalogReader::admission()` and calls
`HostRuntimes::admit`; a Claude or Codex launch also refuses with
`agent_runtime_changed` when the admitted file is not the one the adapter was
handed. The guard it returns keeps the catalog admission only until the SDK
calls `ExecutableUseGuard::spawned` right after the process factory returns,
in `binding.rs` and `deletion.rs`; release drops it too.

The SDK admits before its process factory takes the `AccountGate` lease, so
the read guard spans the lease and the spawn. The lease never waits (it refuses
while a logout holds the account) and nothing awaits, so a publish still waits
only for spawns in progress (`spec_hostrt_022_publish_during_admit`); the
order is modelled in [one conversation start](agent-runtime-start.md).

The session-creation check is `ExecutableUse::check_session`, which the ACP
worker calls right before `session/new` or `session/resume`. It takes a fresh
admission, checks, and drops it before the request is sent; the window between
that check and the adapter's exec is the accepted one above
(`spec_hostrt_019_adapter_cli_rechecked`).

`LocalHostRuntimes::admit` refuses unless the status was settled from the
current capture (`resolving` while one runs, a provisional status never
admits), the pin is the one resolved, the decision under the admission's
snapshot runs, and the file still has the verified identity; a moved pin or
identity re-probes and answers `agent_runtime_changed`
(`spec_hostrt_003_file_swapped_before_spawn`, `spec_hostrt_003_pin_changed_before_spawn`).
A version above an unenforced max-tested is admitted; the admission hands the
process the check its `initialize` answer is held to, and the run above the
tested version is audited there ([check the version the started agent reports](host-agent-runtime-handshake.md)).

A readiness probe (the agent's own sign-in status command) is admitted the same
way and keeps the admission for its bounded run, spawn and wait together, on a
blocking thread; a publish waits for it. A conversation's spawn drops it as
soon as the process starts.

The search and the launch read one search path, `launch_search_path` over the
gateway's login-shell capture (P1-R1a). The launch environment is built from
the capture the conversation start settled; the spawn admits only while that
capture is still the current one, so the environment the process gets is the
one `admit` checked (`spec_hostrt_017_a_launch_built_on_an_older_capture_is_refused_at_spawn`).

Bounds: one agent, two files (PATH copy with versions 0..3, pin target at an
in-band version), one file change, one publish, one pin change, one Re-check.
