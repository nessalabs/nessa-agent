---
id: gateway-agent-runtime-status
title: One agent's runtime status, Re-check and pin
kind: statechart
status: proposed
summary: "HostRuntimes publishes one status per agent with a per-agent
  generation. Every input (capture, catalog snapshot, pin, Re-check, external
  re-probe) starts a new generation, and a probe answer from an older one is
  never published. agents.listRuntimes reads it; agents.checkRuntimes and
  agents.setExecutablePath are commands under agents.manage."
parent: gateway-host-agent-runtimes
sources:
  - crates/nessa-gateway-machines/src/agents/application/launch_sources.rs
  - crates/nessa-gateway-machines/src/agents/infrastructure/launch_sources.rs
  - crates/nessa-gateway-machines/src/agent_programs/describe.rs
  - crates/nessa-auth-adapters/src/cedar/policies.cedar
diagramLinks: {}
model:
  spec: tla/services/gateway/AgentRuntimeStatus.tla
  config: tla/services/gateway/AgentRuntimeStatus.cfg
  steps:
    Init: The gateway starts; the fallback copy is found; a probe is due.
    CaptureLands: The login-shell capture lands and the PATH copy replaces the fallback.
    Publish: The catalog publishes a snapshot that raises the minimum.
    SetPin: agents.setExecutablePath stores a pin to another copy.
    FileReplaced: A copy is replaced on disk; nothing notices yet.
    Recheck: agents.checkRuntimes; the replaced file is seen at the next probe.
    ExternalReprobe: A spawn found the file changed; HostRuntimes re-probes.
    ProbeStart: HostRuntimes probes with the inputs of the current generation.
    ProbeEnd: An answer lands; published only if its generation is current, and sent
      to the window.
    Restart: The gateway restarts with a new gatewayEpoch; generations start again
      from 0.
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-10T05:17:48.053Z
  config: tla/services/gateway/AgentRuntimeStatus.cfg
  modelDigest: 1c124256f96123031a0f9530c8100b9bc802ba6587af3e720cf4b97b85444e25
  states: 1360
  held:
    - TypeOK
    - StatusCurrent
    - ClientCurrent
    - Witness
  broke: []
  unchecked: []
---
# One agent's runtime status, Re-check and pin

The status, its fields and the generation rule are C7's. `HostRuntimes` is the
only writer; every reader (`agents.listRuntimes`, `agents.list`,
`agents.follow`, readiness, admission) reads the one published value.
`GET /onboarding/agents` reads the
[agent readiness cache](../agent-readiness-cache.md), which a published change
refreshes.

~~~mermaid card=lifecycle
stateDiagram-v2
    [*] --> Probing: start / generation 1
    Probing --> Published: answer [stamp = generation] / publish
    Probing --> Probing: answer [stamp < generation] / drop
    Published --> Probing: capture lands, snapshot publish, pin, Re-check, external re-probe / generation + 1
    class Probing working
    class Published done
~~~

## Restarts and the window's order

Generations live in memory and start again when the gateway restarts. Every
answer and push carries `gatewayEpoch`, a random value chosen at each process
start (N5). The window keeps the last status it accepted with its
`(gatewayEpoch, generation)` and accepts a newer one only by that order; an
answer with a different epoch replaces what it holds whatever its
generation. Without the reset, a window that had seen generation 3 before a
restart would refuse every status of the new process until its generation
passed 3, and could show `ready` for a program that is now `outdated`.

## Commands

| Method | Kind | Cedar (C7) | What it does |
| --- | --- | --- | --- |
| `agents.listRuntimes` | read | `agents.read` | Returns the published status of every agent with its generation and `snapshotId`. Never starts a process. |
| `agents.checkRuntimes { agent? , requestId }` | command | `agents.manage`, six per gateway a minute ([pin command](runtime-pin-command.md#re-check-budget)) | Calls `HostRuntimes::recheck`, which recaptures (single flight) and re-probes; answers the new generation at once. The window shows "Checking" until a status at or after that generation arrives on `agents.follow`. |
| `agents.setExecutablePath { agent, path \| null, requestId }` | command | `agents.manage` | Asks `HostRuntimes::validate_candidate`; refuses `agent_executable_invalid` with the reason and stores nothing; otherwise writes the pin to `launch-sources.json` (requested record, file replaced, outcome record) and calls `after_pin_change`, which starts a new generation ([pin command](runtime-pin-command.md)). A pin to an outdated or blocked copy is stored and the status says so. `null` clears it. Live processes keep their program; the next opening uses the pin. |
| `agents.updateRuntimes { agent?, requestId }` | command | `agents.manage` | Has each agent's own program bring itself up to date ([update](agent-runtime-update.md)). The end of an updater starts a new generation, like an external re-probe. |

On team sandboxes and hosted team gateways these commands answer
`agent_runtime_managed` and change nothing (C1). A duplicate `requestId`
follows the existing launch-sources pattern: the same request for the same
target is `request_reused` (it refuses, it does not replay).

## Rules (checked by AgentRuntimeStatus)

| Rule | Invariant |
| --- | --- |
| RUNUPD-002 The published status is the one the current inputs give, once probes for the current generation have landed | `StatusCurrent` |
| RUNUPD-004 A pin, a capture, a snapshot publish, a Re-check and an external re-probe each start a new generation; a probe started before never publishes | `StatusCurrent` with one control per input |
| RUNUPD-021 A window holds the status the gateway publishes now, across a gateway restart: it orders by `(gatewayEpoch, generation)` and resets on a new epoch | `ClientCurrent` |

Bounds: one agent, three copies, at most three inputs and two probes in
flight, one restart (taken with no probe in flight). The window receives each
publication as it happens; reordering of pushes on the wire is the window's
own test, not modelled.
Safety only; convergence is a-resolve's `Converges`.

## Dialog states (desktop, and a desktop connected to an SSH host or cloud box)

| Status (C7) | What the dialog shows | Actions |
| --- | --- | --- |
| `resolving` | Looking for the agent on this computer / on host X | none |
| `ready` + `provisional` | Found; still reading your shell settings | none (a turn waits) |
| `missing` | Not installed here, with the install command for this platform | Copy command, Re-check, Choose file / type a path |
| `unresolved` | Could not read your shell's settings | Re-check |
| `outdated` | Found 2.0.3 at path; Nessa needs 2.1.0 or newer; the exact update command where Nessa can't run it or an update failed | Update or Copy command, Re-check |
| `blocked` | Nessa doesn't support this version | Re-check |
| `update` running (any status) | Updating | none |
| `update` failed (any status) | Why, and the update command | Update, Copy command, Re-check |
| `shadowed` | A newer copy (2.1.4) is at another path | Use newer path (`setExecutablePath`), Re-check |
| `invalid` | Why (unsafe folder, version-manager shim, not this agent) | Choose another path, Re-check |
| `managed` | Provided by this workspace | none |
| `pinned` (any status) | "Using the copy you chose" with the path | Use automatic (`setExecutablePath null`) |

A status may also carry readiness notes (HOSTRT-027, 030): `ANTHROPIC_MODEL` in the account settings `env`, and credential variable names that only the login shell sets. They are read in the same resolution as the status, from that generation's capture, so a note from an older capture is dropped with its status. A note never changes the status or refuses a launch, and names a variable, never its value. The dialog lists each note as one line and the row shows a small icon.
