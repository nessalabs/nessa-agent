---
id: gateway-host-agent-runtime-handshake
title: Check the version the started agent reports
kind: statechart
status: proposed
summary: "A direct agent (its descriptor names no bundled adapter: OpenCode,
  Kiro, Antigravity) names its own program's version in `initialize`. The
  admission that let it start decides whether that version may run a turn:
  exactly the version HostRuntimes verified for the file, or, for a program
  nothing probed (its mock or a configured command), a version inside the band
  of the snapshot its admission holds until the spawn returns. A version above
  an unenforced max-tested runs and is audited first."
parent: gateway-host-agent-runtimes
sources:
  - crates/nessa-sdk/src/application/agent_execution/providers/executable_use.rs
  - crates/nessa-sdk/src/infrastructure/acp/executions/worker.rs
  - crates/nessa-sdk/src/infrastructure/acp/sessions/binding.rs
  - crates/nessa-sdk/src/infrastructure/acp/sessions/deletion.rs
  - crates/nessa-sdk/src/infrastructure/acp/profile.rs
  - crates/nessa-gateway/src/agents/application/reported_version.rs
  - crates/nessa-gateway/src/agents/application/local_host_runtimes.rs
  - crates/nessa-server/src/composition/host_adapter.rs
  - crates/nessa-server/src/composition/agent.rs
sourceRevision: "61819375c7fec1694ada23d86566a2b833c75b23"
diagramLinks: {}
model:
  spec: tla/services/gateway/HostRuntimeHandshake.tla
  config: tla/services/gateway/HostRuntimeHandshake.cfg
  steps:
    Init: The program file is at some version; the band's max-tested is enforced or
      not.
    Probe: HostRuntimes reads the file's version (host launches only).
    FileChange: The file is replaced, possibly between admission and exec.
    Publish: A snapshot blocks a version; it applies to the next spawn.
    Admit: Admission at spawn; a host launch needs a verified version that runs
      under the current snapshot, an unverified one records the snapshot it was
      admitted under.
    Exec: The process starts and runs whatever the file is now.
    Handshake: "`initialize` answers; the admission's check accepts or refuses the
      reported version, and an accepted one above an unenforced max-tested is
      audited."
    Exit: The process ends.
modelCheck:
  sourceRevision: "61819375c7fec1694ada23d86566a2b833c75b23"
  checker: tlc-1.7.4
  date: 2026-12-10T15:59:39.253Z
  config: tla/services/gateway/HostRuntimeHandshake.cfg
  modelDigest: f93d2312848da232d4a910cef872733efaac6211c1dc07ed37d6c12a0e805cab
  states: 657
  held:
    - TypeOK
    - ReadyRunsVerifiedFile
    - ReadyFitsAdmittedBand
    - AboveTestedIsAudited
    - AuditedOnlyAboveTested
  broke: []
  unchecked: []
---
# Check the version the started agent reports

Related: [Start only the program that was checked](host-agent-runtime-launch.md).

Admission at spawn checks the file HostRuntimes verified: its identity and
its version under the snapshot current then. The process that starts runs
whatever the file is at exec, and a direct agent's launcher can start a
different program than the one probed (a script that runs a versioned
install, a file replaced between the check and exec). A direct agent names
its own version in `initialize`, so that answer is checked too, by the
admission that let the process start, before the first turn.

The SDK asks the admission guard for its check (`ExecutableUseGuard::reported_version`)
before the spawn and keeps it for the process's life. Whether `initialize`
names the started program comes from the agent's descriptor (no bundled
adapter), through `AcpProfile::started_program`. The check is the
admission's, not the profile's: no profile keeps a version of its own. For a
CLI a bundled adapter drives (Claude, Codex), `initialize` names the adapter,
which its profile checks exactly; the admission then answers for the CLI file
it verified, so a CLI above an unenforced max-tested is audited the same way.

| Launch | What `initialize` must report |
| --- | --- |
| Host program (HostRuntimes admitted it) | exactly the version verified for the file, else `agent_runtime_changed` |
| Mock or configured command (nothing probed it) | a version inside the band of the snapshot its admission holds until the spawn returns: below the minimum is `agent_runtime_outdated`, blocked or above an enforced max-tested is `agent_runtime_blocked`, unreadable is `agent_runtime_invalid` |
| Direct agent whose admission has no check | nothing: refused `agent_runtime_unresolved` |
| Claude, Codex (bundled adapter) | the adapter version from the shipped harness package, checked by the profile |

~~~mermaid card=lifecycle
stateDiagram-v2
    [*] --> Admitted: admit at spawn [host: verified, runs under current snapshot]
    Admitted --> Started: exec runs the file as it is now
    Started --> Ready: initialize [reported = verified, or fits the admitted band]
    Started --> Refused: initialize [otherwise] / agent_runtime_changed, outdated, blocked, invalid
    Ready --> Ready: above unenforced max-tested / untested_version_launch audited first
    Ready --> [*]: process ends
    Refused --> [*]: process closed, error on the open
    class Admitted working
    class Started working
    class Ready done
    class Refused refused
~~~

A refusal is an error on the provider open, with the same
`executable use admission failed: <code>` text an admission refusal has, so
the caller's existing refusal path takes over. A publish after the spawn does
not change the check a running process is held to; it applies to the next
spawn (contracts N4).

Both versions are read with the catalog's `versionPattern` for the agent, the
one rule the probe of `--version` uses, so a suffix such as `-nightly` never
makes the same program look changed.

A version above an unenforced max-tested is accepted, and the worker records
`untested_version_launch` (agent, version, max-tested, launch id, cause,
initiator) in the execution audit before `session/new`, for a direct agent
and for a wrapped CLI whose verified version is above max-tested alike. A failed audit write
fails the open. A process started only to delete a session runs no turn and
has no execution audit; its check refuses the same versions, but an accepted
one above max-tested is not recorded.

| Rule | Invariant |
| --- | --- |
| HOSTRT-020 A host launch runs a turn only when the started program reports the verified version | `ReadyRunsVerifiedFile` |
| HOSTRT-020, HOSTRT-021 A turn runs only at a version inside the band it was admitted under | `ReadyFitsAdmittedBand` |
| HOSTRT-021 A version above an unenforced max-tested is audited before the turn | `AboveTestedIsAudited` |
| HOSTRT-021 Only such a version is audited | `AuditedOnlyAboveTested` |

Negative controls (`scripts/state-docs/probes/agent-runtimes.mjs`): skipping
the host exact check breaks `ReadyRunsVerifiedFile`; checking a host launch
against the band instead of the exact version breaks `ReadyRunsVerifiedFile`
(a swapped file at another in-band version passes); skipping the band check
of an unverified launch breaks `ReadyFitsAdmittedBand`; dropping the audit
breaks `AboveTestedIsAudited`.

Bounds: one direct agent, one file with versions 1..4 (minimum 2, max-tested
3, enforcement either way), one file change, one publish that blocks 3, both
launch kinds. Not modelled: the wrapped adapters (their adapter check is a
comparison with the shipped package, and their CLI's fit is the verified
version's, decided at admission) and several processes at once (each holds its own check).
