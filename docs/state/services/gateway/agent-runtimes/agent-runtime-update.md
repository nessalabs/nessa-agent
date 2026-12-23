---
id: gateway-agent-runtime-update
title: Update an agent's CLI from Nessa (deferred)
kind: statechart
status: proposed
summary: "Kept as the design for a later phase that would run only the vendor's
  own self-update on a native user install. Alpha runs no vendor updater:
  outdated shows the exact update command, Re-check and Use newer path, and no
  maintenance fence is built."
parent: gateway-agent-runtime-status
sources:
  - crates/nessa-gateway-machines/src/agents/application/launch_sources.rs
  - crates/nessa-gateway-machines/src/agents/application/accounts/admission.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/AgentRuntimeUpdate.tla
  config: tla/services/gateway/AgentRuntimeUpdate.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-10T05:17:48.977Z
  config: tla/services/gateway/AgentRuntimeUpdate.cfg
  modelDigest: cd424182929cb5f00c208850da7dca254977c57d840a2793445b676f55dc8383
  states: 1319
  held:
    - TypeOK
    - NoOpenWhileUpdating
    - OneUpdaterPerRequest
    - DuplicateGetsFirstOutcome
    - FenceNeverStuck
    - AuditBeforeSuccess
    - InUseLeavesStateUnchanged
    - UpdatedWhatWasPinned
    - NoTurnEndedByUpdate
    - Witness
  broke: []
  unchecked: []
---
# Update an agent's CLI from Nessa (deferred)

If a later phase builds it: `agents.updateRuntime { agent, requestId }` under
`runtime.manage`; a per-agent maintenance slot shared with
`setExecutablePath`; a fence in the AccountGate that refuses every opening of
the agent; parking of idle chats only; refusal `agent_runtime_in_use` while a
turn runs; one typed updater as an admitted opening; the answer only after
HostRuntimes publishes a generation at or after the updater's exit; a durable
journal so one request id runs at most one updater and a duplicate hears the
first outcome; a start sweep that ends an updater left by an older run.

~~~mermaid card=lifecycle
stateDiagram-v2
    [*] --> Idle
    Idle --> Idle: request [journal has an outcome] / answer the recorded outcome
    Idle --> Draining: request [no record] / take slot, raise fence
    Draining --> Draining: idle chat / park it (never a chat mid-turn)
    Draining --> Idle: drain limit [a turn still runs] / lower fence, refuse agent_runtime_in_use
    Draining --> Updating: no lease on the agent / record started, admit updater
    Updating --> Reprobing: updater exits / HostRuntimes generation + 1
    Reprobing --> Settling: status published for that generation
    Settling --> Idle: terminal record written / lower fence, answer
    Settling --> Idle: record not written / lower fence, answer not_confirmed
    class Idle start
    class Draining working
    class Updating working
    class Reprobing waiting
    class Settling working
~~~

| Rule (later phase) | Invariant |
| --- | --- |
| RUNUPD-010 No opening of the agent while its updater runs, across a restart | `NoOpenWhileUpdating` |
| RUNUPD-011 One request id runs at most one updater | `OneUpdaterPerRequest` |
| RUNUPD-012 A duplicate hears the first outcome, from the journal | `DuplicateGetsFirstOutcome` |
| RUNUPD-013 The fence is lowered on every path | `FenceNeverStuck` |
| RUNUPD-014 No outcome before its terminal record is durable | `AuditBeforeSuccess` |
| RUNUPD-015 An in-use refusal records nothing and changes nothing | `InUseLeavesStateUnchanged` |
| RUNUPD-006 A pin and an update on one agent never interleave | `UpdatedWhatWasPinned` |
| RUNUPD-018 An update never ends a running turn (round 2, reviewer control U1) | `NoTurnEndedByUpdate` |

What the later phase must add before it is built (review F9): the first probe
after a restart runs after the start sweep; ending an orphan updater bumps the
generation; other writers to the same file (the vendor's own auto-update in a
terminal, a package manager, a second gateway sharing HOME) are covered by
a-resolve's identity check and re-probe, not by the fence.
