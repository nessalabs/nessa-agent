---
id: gateway-host-agent-runtimes
title: Find each agent's program on this computer
kind: statechart
status: proposed
summary: "The gateway captures the login shell's environment, finds each agent
  CLI in a fixed order (pin, login-shell PATH, process PATH, catalog fallback
  paths), reads its version, and reports one status per agent. Whether the
  program is found and whether its launch environment is ready are two facts;
  only both together admit a launch."
parent: gateway
sources:
  - crates/nessa-login-shell/src/infrastructure/account.rs
  - crates/nessa-login-shell/src/search_path.rs
  - crates/nessa-gateway-machines/src/agents/application/host_environment.rs
  - crates/nessa-gateway-machines/src/agents/application/login_shell.rs
  - crates/nessa-server/src/composition/host_environment.rs
  - crates/nessa-server/src/composition/startup_capture.rs
  - crates/nessa-server/src/composition/agent.rs
  - crates/nessa-gateway-machines/src/agents/infrastructure/vendors/claude/settings.rs
  - crates/nessa-gateway-machines/src/agents/infrastructure/vendors/claude/auth_status.rs
  - crates/nessa-gateway-machines/src/agents/infrastructure/vendors/codex/provider.rs
  - crates/nessa-gateway-machines/src/agents/application/accounts/launch.rs
  - crates/nessa-server/src/composition/mcp_servers.rs
  - crates/nessa-server/src/composition/current_agent.rs
  - crates/nessa-server/src/composition/host_adapter.rs
  - crates/nessa-gateway-machines/src/agents/domain/runtime_resolution.rs
  - crates/nessa-gateway-machines/src/agents/application/local_host_runtimes.rs
  - crates/nessa-gateway-machines/src/agents/infrastructure/runtime_probe.rs
  - crates/nessa-gateway-machines/src/agents/application/launch_sources.rs
  - crates/nessa-gateway-machines/src/agents/application/readiness.rs
  - crates/nessa-gateway/src/server/entrypoint/agents.rs
sourceRevision: "e9928ec2de9e31dfb332e4c9a325cd873b42d006"
diagramLinks: {}
model:
  spec: tla/services/gateway/HostRuntimeResolution.tla
  config: tla/services/gateway/HostRuntimeResolution.cfg
  steps:
    Init: The gateway starts and begins one login-shell capture.
    Recheck: An admin pressed Re-check; the running capture is killed and a new one
      starts.
    ExternalReprobe: A spawn found the file changed; every candidate is asked again.
    CaptureFinish: The current capture finished or failed; the launch environment is
      now known.
    Publish: The catalog published a new snapshot that raises the minimum.
    SetPin: An admin pinned a program with agents.setExecutablePath.
    ProbeStart: The gateway asks one candidate for its version.
    ProbeFinish: A version answer of the current generation lands.
    FileChange: A program was installed, replaced or removed; nothing notices yet.
    ProfileEdit: The person changed their shell profile; nothing notices yet.
    Launch: A conversation start is admitted.
    Readiness: A readiness answer (auth status) runs under the launch environment.
    GatewayStops: The gateway stops, however it stops, while a capture runs; the
      capture's shell goes with it.
modelCheck:
  sourceRevision: "e9928ec2de9e31dfb332e4c9a325cd873b42d006"
  checker: tlc-1.7.4
  date: 2026-12-29T06:09:39.160Z
  config: tla/services/gateway/HostRuntimeResolution.cfg
  modelDigest: 3600051f808dbb1f74f976554f09dff1a3549a782decadd1a30ea489fe15fefe
  states: 1321
  held:
    - TypeOK
    - SingleFlight
    - NoCaptureOutlivesGateway
    - NoMissingWhileCapturing
    - KnownTruthful
    - CaptureTruthful
    - ShadowedOnlyWithNewer
    - ReadyInBand
    - OrderFollowsContract
    - LaunchHasCapturedEnv
    - ProvisionalNeverAdmits
    - Converges
  broke: []
  unchecked: []
---
# Find each agent's program on this computer

Related: [Start only the program that was checked](host-agent-runtime-launch.md), [Check the version the started agent reports](host-agent-runtime-handshake.md), [One agent's runtime status, Re-check and pin](agent-runtime-status.md).

Nessa runs the agent CLIs the person installed. `HostRuntimes` is the only
owner of which program an agent runs (contract C1); `HostEnvironment` is the
only owner of the launch environment (C2). The contract sections C1 to C9 and
the round 3 decisions N1 to N10 named on these pages are the shared contract
of [#2109](https://github.com/nessalabs/nessa-agent/issues/2109), settled in
its decision record. `HostEnvironment` (P1-R1a) and `HostRuntimes` (P1-R1b)
are built. The window, setup, readiness and the launch path read their answers
and never look for programs themselves.

## Current behavior

Every gateway (desktop service, SSH host, cloud box, developer loop) captures
its own login shell through `HostEnvironment`
(`crates/nessa-gateway-machines/src/agents/application/host_environment.rs`). The
adapter, `crates/nessa-login-shell`, asks the shell named in the account
record, from the account's home, with a cleared environment, `TERM=dumb`, its
own session and process group, random markers around each answer, a 5 s
deadline per probe, a 10 s budget per capture, a 2 s reap and a 64 KiB output
cap. It returns `PATH`, the values of the provider selector and plumbing
variables the agent descriptors list (`LaunchFacts::shell_environment`), and
the names of the credential variables that are set. A credential value is
never printed by the shell: its presence is asked with `printenv` into
`/dev/null`. No value is logged.

One capture runs at a time. `recapture()` cancels the running one, joins its
worker (whose shell's process group is killed) and only then starts the next;
an answer from a superseded generation is dropped. A worker that cannot start
or that panics leaves the capture `Failed`, never `InFlight`.

The agent's `PATH` is the captured login `PATH` followed by the entries of the
gateway's own `PATH` that it does not already hold
(`launch_search_path`, the one builder, used by `HostRuntimes` for candidates
and admission and by composition for the launch), so a developer loop or an
eval world keeps the programs it put on its own `PATH`. Before the capture is
ready, or after it failed, the agent gets the gateway's own `PATH`.

A conversation start, and a deletion of an agent's session record, waits for
the capture of the current generation to finish or fail, for at most the
capture budget plus the reap (`SETTLE_LIMIT`), and builds its probe files and
its launch environment from that one settled capture (C2). In composition an
installed program's launch is built only on `AtCapture`, which only a settle
or a read of the current capture makes, so no path can build one from the
startup capture. A readiness answer uses the capture current when it is asked and
answers unknown while one is in flight. A launch of an installed program
records the capture it was built with; at spawn, if a Re-check has replaced
that capture, the spawn is refused `agent_runtime_changed` and the next start
builds again. Agents composed once at startup (a configured fixed command) and
their readiness keep the startup capture. The desktop no longer writes
`NESSA_AGENT_PATH`; its service definition carries the system `PATH`
(`SearchPath::system()`) for the gateway process itself.

The captured provider selectors and plumbing reach the agent's launch
environment (`shell_environment` in `composition/agent.rs`): the captured value
wins and the gateway's own value fills a name the capture lacks, so a service
definition that sets one keeps it. No credential value from the shell or the
gateway is passed (C2). Selectors stay in the identity environment, which the
restoration fingerprint hashes; provider files (the AWS config and
credentials files) and network plumbing (proxy, CA) move to the runtime
environment, which it does not. An account other than the default drops every
selector, provider file and credential name and keeps only network plumbing, so
its own folder decides its provider (HOSTRT-008). A team chat run on this
machine (`AcpConfig::for_host`) keeps the same network plumbing and nothing
else of the person's provider.

Claude then reads the account's own `settings.json` (its `CLAUDE_CONFIG_DIR`,
else `~/.claude`; `vendors/claude/settings.rs`). A selector or plumbing name in
its `env` replaces the captured value (the effective value, N10), so it is
hashed the way the CLI applies it; every other name, credentials included, goes
to the process unhashed and is never logged. `modelOverrides`,
`awsAuthRefresh`, `awsCredentialExport`, `gcpAuthRefresh` and `apiKeyHelper`
are sent as session settings beside Nessa's, which win. The `user` settings
source itself is not loaded, so its permission rules, plugins and directories
cannot widen the approval preset (HOSTRT-028, measured). Claude's readiness
asks the resolved program `auth status --json` under the same launch
environment and account folder after Nessa's kept key, the credentials file
and the keychain; Bedrock and Vertex answer `third_party` and count as signed
in (HOSTRT-006).

Codex reads the account's own `config.toml` (its `CODEX_HOME`, else
`~/.codex`; `vendors/codex/provider.rs`). Its `login status` reports only an
OpenAI login, whatever provider the file selects (measured on 0.175.0). It is
still asked first and its yes, or a question it did not answer, stands; after
its no, or when there is no program to ask, a selected custom `model_providers` entry counts when it names no
`env_key`, or its `env_key` is set in the launch environment and is not a name
another agent or Nessa owns; `openai` and an entry marked
`requires_openai_auth` leave the answer to `login status` (HOSTRT-013). On the
default account the selected entry's `env_key` is taken from the gateway's own
environment as a credential, unhashed and never logged, for both the launch
and the readiness probe, mock launches included; a key that names a variable
the launch already holds, one any agent descriptor names, or a `NESSA_` name is
not taken. An account other than the
default and a team chat get none of it.

The gateway serves while the first capture runs. MCP servers and background
tasks ask `StartupSearchPath` for their `PATH` as each one starts, and wait for
it there: it answers with the first capture that settles and keeps that answer
for the life of the process, so a Re-check or a later capture changes agent
launches only. Using a changed `PATH` there needs a gateway restart. When that
capture fails or times out, those two start with the gateway's own `PATH` and
nothing else. One with a `PATH` of its own neither waits nor takes this one,
and a stop ends the wait. The configured MCP launches never hold this `PATH`,
so the digests stand-ins are admitted by do not depend on when the capture
ends. The helper programs of simulators and compute accounts wait for the
current capture the same way (`program_env`). Bundled and keyed agents are built
when a conversation starts; only an agent configured by hand without a key, on a
gateway without bundled agents, is built from the capture at startup
(`capture_to_build_from`), and with one startup waits for it. Startup also
waits when the last gateway was stopped while closing a thread, because
finishing that close may need its agent. Each wait is at most `SETTLE_LIMIT`,
and starts again when a Re-check replaces the capture.

~~~mermaid
sequenceDiagram
    participant G as Gateway
    participant S as Login shell
    participant P as StartupSearchPath
    participant M as MCP server or task
    G->>S: capture begins
    G->>P: of(environment, own PATH)
    opt an agent built from the capture at startup
        S-->>G: settled
    end
    G->>G: serves
    M->>P: search_path() as it starts
    S-->>P: first capture settles
    P-->>M: PATH, the same one from now on
~~~

## Proposed behavior

~~~mermaid card=lifecycle
stateDiagram-v2
    [*] --> Resolving: gateway starts / capture begins
    state Resolving {
        [*] --> Capturing
        Capturing --> Probing: capture of this generation finished or failed / generation + 1
        Probing --> Probing: answer of the current generation / record version
    }
    Resolving --> Ready: first present candidate in band, capture finished
    Resolving --> Missing: capture finished, no candidate present
    Resolving --> Unresolved: capture failed, no candidate present
    Resolving --> Outdated: first candidate below minimum or blocked, none newer in band
    Resolving --> Shadowed: first candidate out of band, a later one newer and in band
    Ready --> Resolving: Re-check, publish, pin, external re-probe / generation + 1
    Missing --> Resolving: Re-check / generation + 1
    Unresolved --> Resolving: Re-check / generation + 1
    Outdated --> Resolving: Re-check, publish, pin / generation + 1
    Shadowed --> Resolving: Re-check, pin / generation + 1
    class Resolving working
    class Ready done
    class Missing refused
    class Unresolved uncertain
    class Outdated refused
    class Shadowed waiting
~~~

Status names and fields are C7's enum (`blocked`, `invalid`, `managed` are
derived the same way and are unit-tested, not modelled). While the capture
runs, a fallback-path program already verified and in band may show as Ready
with `provisional`: display only. A provisional Ready never admits a launch,
and nothing (launch or readiness answer) runs before the capture of the current
generation has finished or failed (C2). After a failed capture the launch
environment is the gateway's own plus user settings, and the status says so.

## As built (R1b)

`LocalHostRuntimes` (nessa-gateway) implements `HostRuntimes`. The decision
over probed candidates is the pure `runtime_resolution::decide`; the file
checks and the version question are the `RuntimeProbe` port, whose local
adapter `LocalRuntimeProbe` is a registered process adapter. Pins come through
the `RuntimePins` port (`NoRuntimePins` until the pin store lands).

- Each agent has its own generation. A capture tick re-probes every agent; a
  catalog publish recomputes every status from the stored facts under the new
  snapshot without asking the files again; Re-check asks `HostEnvironment`
  for a new capture and forgets cached version answers.
- A probe's answer is applied only if its generation is still current.
- The version question runs with a cleared environment (`PATH` from the
  capture, `HOME`, run from home), no stdin, its own process group, 3 s and
  64 KiB at most, at most four at once; on timeout its whole process group
  is killed. The folder the program was found in comes first on that `PATH`,
  so an npm or nvm `#!/usr/bin/env node` script finds its own node. Only an
  answer is cached, by file, identity, arguments and search path; a cache
  cleared by Re-check is not refilled by a question asked before it.
- A publish whose detection rules (names, fallback paths, version question or
  pattern) differ for an agent re-probes that agent; otherwise it only
  recomputes.
- A candidate whose path has a `shims` folder or names a version manager's
  shim, that lives under a temporary folder, that is not a regular file or not
  executable, or whose file or any folder above it others can write is
  `invalid` with that reason; resolution skips it.
- The composition reads `status` only once it settles (at most 5 s at a cold
  open), so a turn never sees a status of an older capture.

## Candidates and order

In order (C1): the pin from `launch-sources.json`, the captured login-shell
PATH, the process PATH, the catalog fallback paths for this platform. The
first candidate that is present wins; a later candidate only matters for
Shadowed. Each candidate is canonicalized and checked (regular executable,
safe ancestors, no version-manager shim) before it is probed, and then asked
its version by the path it was found at, with HOME as working directory, so
a launcher that dispatches on its name answers as it does in a shell
(HOSTRT-042); a refused candidate is `invalid` with its reason when nothing
else is usable. The two PATHs together give at most `max_candidates` (16)
candidates; the catalog's fallback paths (at most four) come after them and
are never cut (HOSTRT-041), so a long PATH cannot hide `~/.claude/local/claude`. Relative and empty PATH entries are
dropped (`crates/nessa-login-shell/src/search_path.rs`), and `SearchPath::excluding(staged runtime)` keeps Nessa's own
node off the list.

## Owners

| Fact | Owner | Readers |
| --- | --- | --- |
| Launch environment of the current capture (PATH, provider selectors, plumbing; never credentials) | `HostEnvironment` (C2) | `HostRuntimes`, the launch path, readiness |
| Candidate list and order | `HostRuntimes` (C1) | none outside |
| Version and file identity per candidate | `HostRuntimes` probe lane | admission, status |
| Minimum, blocked and max-tested versions | the current `CatalogSnapshot` (C6) | `HostRuntimes`; status is computed against the current snapshot only |
| Pin | `launch-sources.json`, written only by `agents.setExecutablePath` (C1) | `HostRuntimes` |
| Per-agent status and generation | `HostRuntimes` (C7) | `agents.listRuntimes`, `agents.list`, readiness, admission; each change refreshes the [agent readiness cache](../agent-readiness-cache.md) that `GET /onboarding/agents` serves (starts no process) |

## Generations and what is dropped

Per agent, one `generation` (C7). It goes up on every input: a capture that
lands, a snapshot publish, a pin change, a Re-check, an external re-probe. An
answer stamped with an older generation is dropped when it lands. Captures
are single flight: a Re-check kills the running capture before starting the
next, so there is never more than one. The capture's shell runs in its own
session, so a signal to the gateway's process group does not reach it; on
Linux the kernel kills it when the gateway goes (parent-death signal, set
before the shell starts and checked against a parent already gone). On other
systems a gateway that stops without dropping its environment can leave the
shell to finish on its own.

## Rules (checked by HostRuntimeResolution)

| Rule | Invariant |
| --- | --- |
| HOSTRT-001 Never Missing or Unresolved while the capture that could find the program runs | `NoMissingWhileCapturing` |
| HOSTRT-002 An answer or capture from an older generation never changes what is known | `KnownTruthful`, `CaptureTruthful` |
| HOSTRT-004 Shadowed only when a later candidate is verified newer and in band | `ShadowedOnlyWithNewer` |
| HOSTRT-005 After the last change and a Re-check, the status settles on what disk and profile say (needs a Re-check or an external re-probe: nothing watches files) | `Converges` (liveness) |
| HOSTRT-014 At most one capture is in flight; Re-check supersedes it | `SingleFlight` |
| HOSTRT-045 No capture's shell outlives the gateway that started it, however the gateway stops | `NoCaptureOutlivesGateway` |
| HOSTRT-015 Ready is never reported below the minimum of the current snapshot, provisional included | `ReadyInBand` |
| HOSTRT-016 The candidate that wins is the first present one in C1 order | `OrderFollowsContract` |
| HOSTRT-017 No launch and no readiness answer without the launch environment of the current capture | `LaunchHasCapturedEnv` |
| HOSTRT-018 A provisional Ready never admits a launch | `ProvisionalNeverAdmits` |

Bounds and omissions: one agent, three candidates (pin, login PATH, fallback;
the process PATH has the same visibility as the fallback and its rank is a
unit test), versions absent / below minimum / in band, one input change of any
kind (file, profile, pin, publish). Not modelled: sign-in evidence, probe time
out and output cap (a time out is an answer: `invalid`), candidate hardening,
several agents (they share only the probe lane's bound).
