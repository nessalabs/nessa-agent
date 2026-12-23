---
id: gateway-runtime-pin-command
title: Pin an agent's program (agents.setExecutablePath)
kind: statechart
status: implemented
summary: "An admin pins the file an agent's own program is. The path is
  validated by HostRuntimes, stored in launch-sources.json beside the mock
  choice with requested and outcome records, and HostRuntimes starts a new
  generation whose probe reads the stored pin. A failed write or outcome record
  still starts the generation, so what is published follows what is stored."
parent: gateway-agent-runtime-status
sources:
  - crates/nessa-gateway-machines/src/agent_programs/mod.rs
  - crates/nessa-gateway-machines/src/agents/application/launch_sources.rs
  - crates/nessa-gateway-machines/src/agents/infrastructure/launch_sources.rs
  - crates/nessa-gateway-machines/src/agents/application/runtime_commands.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/RuntimePinCommand.tla
  config: tla/services/gateway/RuntimePinCommand.cfg
  steps:
    Init: Two setExecutablePath commands for one agent arrive; one path may be
      invalid.
    Validate: HostRuntimes::validate_candidate; an invalid path ends the command
      with its reason.
    StoreFails: The requested record or the file write fails before the file moves;
      after_pin_change still runs.
    Store: The requested record is written and launch-sources.json is replaced.
    StoredButFails: The file is replaced but its directory sync fails.
    Outcome: The outcome record is written.
    AfterPin: HostRuntimes::after_pin_change starts a new generation.
    GiveUp: A failed command ends without starting a generation (only in a control).
    ProbeStart: HostRuntimes probes with the pin stored now.
    ProbeEnd: A probe answer is published only if its generation is current.
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-10T09:22:21.351Z
  config: tla/services/gateway/RuntimePinCommand.cfg
  modelDigest: 326183fb7bef7f8cd88f9ed7940c0b97875f348db4d571021d9fc4af6b936582
  states: 290
  held:
    - TypeOK
    - PinSeen
    - NothingInvalidStored
    - Witness
  broke: []
  unchecked: []
---
# Pin an agent's program (agents.setExecutablePath)

The pin is one fact with one writer and one reader. `agents.setExecutablePath`
writes it, as the `pins` member of `launch-sources.json`; `HostRuntimes` reads
it at every probe through `LaunchSourcePreferences::selection().pin(agent)`.
The mock choice in the same file is a separate fact: a mocked agent runs its
mock whatever its pin, and `agents.setLaunchSource` never clears a pin.

~~~mermaid card=lifecycle
stateDiagram-v2
    [*] --> Validating: setExecutablePath(agent, path)
    [*] --> Storing: setExecutablePath(agent, null)
    Validating --> Refused: invalid / agent_executable_invalid + reason
    Validating --> Storing: valid / the path as asked
    Storing --> Refused: request id used for another setting / request_reused
    Storing --> Announced: requested record, file replaced, outcome record / after_pin_change
    Storing --> Announced: file replaced, sync or outcome record fails / after_pin_change, answer the failure
    Announced --> [*]: answer the status at the new generation
    Refused --> [*]
    class Validating working
    class Storing working
    class Announced done
    class Refused failed
~~~

## Order inside one command

1. A managed gateway answers `agent_runtime_managed` before anything is read.
2. A path that cannot be kept (not absolute, longer than the schema's path
   bound, or holding control characters) is `invalid_request` before anything
   is read: `ExecutablePin` takes the generated bound, and the schema's pattern
   refuses the same control characters. A path that can is validated on the
   gateway's own computer, through every link it passes, and the path as asked
   is what is stored, because the program is started by that path
   (HOSTRT-042). `null` clears the pin and validates nothing.
3. A request id (per agent and principal) already used is looked up first, by
   the path the caller typed: the same path reuses its first attempt's stored
   pin without validating again; another path or setting is
   `request_reused`.
   A retry of an unfinished command is judged by its own agent's setting: each
   setting (an agent's source, an agent's pin) keeps its own revision and last
   writer in `launch-sources.json`, so a change to another agent or to the
   same agent's other setting never turns a retry into `request_reused`.
   The change then goes through the launch-sources store:
   requested record (with the typed path), file replaced through a private
   temporary file, outcome record. A retry of a finished command changes
   nothing. A file that would exceed the store's limit is not written.
4. `after_pin_change(agent)` runs after every attempt that reached the store,
   including one whose requested record, write, directory sync or outcome
   record failed, because the file may already hold the new pin. It publishes `resolving` at the new
   generation before it returns, so the answer's status carries it.
5. `after_pin_change` takes no path. The probe it starts reads the pin stored
   when it starts, so two commands that interleave settle on the stored one.

## Re-check budget

`agents.recheckRuntimes` is a command under `runtime.manage`. A managed gateway
refuses it first. A request id the same principal used among the gateway's
last `x-recheckBudget.remembered` Re-checks answers that Re-check's generations again (the same agent) or
`request_reused` (another), and spends nothing. Each gateway then accepts
`x-recheckBudget.perWindow` Re-checks in any `x-recheckBudget.windowMs` of the
monotonic clock (`RecheckCommands`, reading the generated
`RECHECKS_PER_WINDOW` and `RECHECK_WINDOW_MS`); the next one answers `rate_limited` with `retryAfterMs` (rounded up), spends nothing
and starts no capture. A Re-check HostRuntimes refuses still counts. The
ledger lock is not held while HostRuntimes looks again: the request id is
remembered first, a concurrent duplicate is answered `temporarily_unavailable`,
and a refused or panicked look forgets the id (a drop guard) so its retry is
tried again.

## Pins reach the program finder

`LaunchSourcePreferences` is the `RuntimePins` that `LocalHostRuntimes`
reads at each probe. The composition opens it only with the agents, after
`HostLaunch::start`, so `HostLaunch` holds the pins late-bound: until
`read_pins_from` hands them over, every program read and every spawn
admission answers `resolving`, so a pinned agent never starts from another
copy; the handover starts a generation for each pinned agent. The codes and
their `details` are the schema's `AgentRuntimeCommandErrorCode`,
`AgentExecutableInvalidDetails` and `AgentRuntimeRateLimitedDetails`.
Single flight of the capture itself is `HostEnvironment`'s.

## Status on the wire

`agents.runtimeStatus`, `agents.list` (`runtimes`) and every `agents.follow`
frame read the one published status. A follow of the agents wakes on
`HostRuntimes::changes()`, so a window waiting for a Re-check or pin
generation receives it there.

## Rules (checked by RuntimePinCommand)

| Rule | Invariant | Control |
| --- | --- | --- |
| RUNUPD-003 An invalid path is never stored | `NothingInvalidStored` | Store a path before validating it |
| RUNUPD-004 Once every command has ended and the probes have landed, the published pin is the stored pin | `PinSeen` | Start a generation only on success; hand the probe the command's own path; publish a stale probe answer |

Bounds: one agent, two commands at once (two valid paths, or one valid and
one invalid), at most one storage or audit fault, two probes in flight.
