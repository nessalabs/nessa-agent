---
id: gateway-host-agent-runtime-launch
title: Start only the program that was checked
kind: statechart
status: proposed
summary: "HostRuntimes::admit runs at spawn under a synchronous catalog read
  guard, after the AccountGate lease, and starts a process, by the path it was
  found at, only if the verified entry is for the current pin, that path still
  resolves to the verified file with the identity that was verified, the version
  satisfies the current snapshot, and the launch environment of the current
  capture is ready. A wrapped agent's CLI is checked again at session creation."
parent: gateway-host-agent-runtimes
sources:
  - crates/nessa-server/src/composition/host_adapter.rs
  - crates/nessa-server/src/composition/current_agent.rs
  - crates/nessa-gateway/src/agents/application/local_host_runtimes.rs
  - crates/nessa-sdk/src/infrastructure/acp/executions/worker.rs
  - crates/nessa-sdk/src/infrastructure/acp/sessions/binding.rs
  - crates/nessa-sdk/src/application/agent_execution/providers/executable_use.rs
sourceRevision: "5f9b6d46f9d6eef603e2c8973c83344d7689377a"
diagramLinks: {}
model:
  spec: tla/services/gateway/HostRuntimeLaunch.tla
  config: tla/services/gateway/HostRuntimeLaunch.cfg
  steps:
    Init: The agent's program on PATH is a link to a file at some version; no pin.
    ProbeStart: The gateway reads the file the pinned or found path resolves to, and
      its identity, and asks the path its version.
    ProbeFinish: The answer arrives; the file and identity are read again, and the
      answer becomes the verified entry only if they are unchanged.
    FileChange: The program on PATH is replaced or removed.
    Retarget: The link on PATH is moved to another tool's file, while the version is
      asked or after it was verified.
    Publish: A snapshot raises the minimum and blocks a version.
    SetPin: An admin pins another copy; the old entry is dropped.
    Recheck: A Re-check starts a new capture; the launch environment is not ready
      until it lands.
    CaptureDone: The capture landed.
    Spawn: admit at spawn; start it by its path, or refuse and re-probe if the path
      or identity moved.
    SessionNew: The adapter starts the CLI by the same path; path, identity and
      snapshot are checked again.
    Exit: The process ends.
modelCheck:
  sourceRevision: "5f9b6d46f9d6eef603e2c8973c83344d7689377a"
  checker: tlc-1.7.4
  date: 2026-12-12T11:27:24.145Z
  config: tla/services/gateway/HostRuntimeLaunch.cfg
  modelDigest: 3817fd82b740fa83138bfa11567ca183d826ac41ad270c8b1699fb0664433809
  states: 1928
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
    Verified --> Refused: admit [path or identity moved] / agent_runtime_changed, re-probe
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

A program is asked its version and started by the path it was found at or
pinned by, never by the file that path resolves to (HOSTRT-042): a launcher
that serves several tools from one file, as a version manager or a company
tool launcher does, tells them apart by the name it was started under, and
`<file> --version` answers as some other tool or not at all. The path is
resolved for the identity and safety checks; at spawn and at session creation
it must still resolve to the verified file with the verified identity, or the
start is refused with `agent_runtime_changed` and re-probed.

For Claude and Codex Nessa starts the bundled node adapter and passes the
found path in `CLAUDE_CODE_EXECUTABLE` / `CODEX_PATH`; the
adapter starts the CLI at session creation (C1). Nessa checks the identity
again at session creation and checks it against the current snapshot there
too (C1), under the same read guard, because a block published between the node spawn and
session creation would otherwise be bypassed. The window between that check
and the adapter's exec is accepted for alpha and is not modelled. Measure
first whether the adapter starts the CLI more than once per process; if it
does, each start is a session creation and is checked.

For OpenCode, Kiro and Antigravity the spawned process is the checked file, started by its path,
and the version it reports in `initialize` must be the verified one
([check the version the started agent reports](host-agent-runtime-handshake.md)).

A block or a raised minimum published while a process runs does not end it.
It applies to the next spawn: a new session, a resume, or a respawn after the
process exits.

| Rule | Invariant |
| --- | --- |
| HOSTRT-003 A started process is a file whose identity equals the verified one and whose version satisfies the snapshot current at spawn | `LaunchVerified` |
| HOSTRT-003 The started file is the one the current pin names | `LaunchRunsPinnedFile` |
| HOSTRT-042 A process is started by the path that was found or pinned, which still resolves to the verified file | `LaunchRunsPinnedFile`, `LaunchVerified`, `CliIsVerified` |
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

The session-creation check is the started process's
`ReportedVersion::check_session` (below), which the ACP worker calls right
before `session/new` or `session/resume`, after the shared
`ExecutableUse::check_session`. It takes a fresh admission, checks, and drops
it before the request is sent; the window between
that check and the adapter's exec is the accepted one above
(`spec_hostrt_019_adapter_cli_rechecked`).

`LocalHostRuntimes::admit` refuses unless the status was settled from the
current capture (`resolving` while one runs, a provisional status never
admits), the pin is the one resolved, the decision under the admission's
snapshot runs, and the found path still resolves, through the same safety
checks (`RuntimeProbe::inspect`), to the verified file with the verified
identity; a moved pin, link or identity re-probes and answers
`agent_runtime_changed` (`spec_hostrt_003_file_swapped_before_spawn`,
`spec_hostrt_003_pin_changed_before_spawn`, `spec_hostrt_042_link_moved_before_spawn`).
`AdmittedRuntime` carries both: `program`, the path that is started, and
`executable` with its identity, the file it resolved to.

A version answer is kept only if the path still resolves to the same file with
the same identity once the answer is in; otherwise it is dropped uncached and
the candidate is asked again, at most three times
(`spec_hostrt_042_link_moved_while_its_version_is_asked`). A link moved away
and back while one answer runs is not seen; that is the accepted exec window.

Because the started path stays the same when an update replaces the file
behind it, each admitted process keeps the file and identity it was admitted
on (`AdmittedProcess`, handed to the SDK as the process's `ReportedVersion`).
Right before `session/new` or `session/resume` the worker asks that process's
`ReportedVersion::check_session`, which admits again and refuses with
`agent_runtime_changed` when the path now resolves to a different file
(`spec_hostrt_042_file_changed_behind_its_path_after_spawn`,
`spec_hostrt_042_a_process_whose_file_was_replaced_opens_no_session`). The
check is per process because one `ExecutableUse` serves every process started
from one launch; the shared `ExecutableUse::check_session` keeps only the
catalog listing check. This is the model's `CheckIdentityAtSession` against
`running.id`. The warm-up key
(`launch_fingerprint`) hashes the started path, so an update behind a stable
path does not run the warm-up again: the first conversation after it pays the
agent's first-run scan. That costs time once, not correctness.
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

Bounds: one agent, a found name that links to file A (versions 1..3, may
change to 0..3) and can be moved to file B (another tool, version 0), a pin
target at an in-band version, one file change or link move (a move only
while the version is asked or between a verified answer and the CLI's exec), one publish, one pin change,
one Re-check. Distinct files never share an identity.
