---
id: desktop-agent-runtimes
title: See and fix each agent's program in Settings
kind: statechart
status: implemented
parent: desktop-workspace
summary: Settings › Connections › Agents shows each agent's runtime status as
  the window's gateway publishes it, with the catalog's install or update
  command to copy. Re-check and a pinned path are commands; the row says
  "Checking" from the press until a status at or after the generation the
  command started arrives, and an older status never replaces a newer one.
sources:
  - docs/state/tla/services/desktop/workspace/DesktopAgentRuntimes.tla
  - src/desktop/workspace/model/agent-runtimes.ts
  - src/desktop/workspace/adapters/gateway/gateway-source.ts
  - src/desktop/workspace/adapters/gateway/multi-gateway-source.ts
  - src/desktop/workspace/application/usecases/updates.ts
  - src/desktop/settings/model/runtime-checks.ts
  - src/desktop/settings/adapters/agent-runtimes-gateway.ts
  - src/desktop/settings/ui/agent-runtimes-provider.tsx
  - src/desktop/settings/ui/agent-runtimes-tab.tsx
  - src-tauri/src/channel_paths.rs
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/DesktopAgentRuntimes.tla
  config: tla/services/desktop/workspace/DesktopAgentRuntimes.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-10T17:53:21.231Z
  config: tla/services/desktop/workspace/DesktopAgentRuntimes.cfg
  modelDigest: 87a52f5f0726af9d6e83f349bd9b197f25b5431c1bdbb2c2789f8fc1a2739f4a
  states: 604
  held:
    - TypeOK
    - DoneMeansSeen
    - HeldCurrent
    - NeverOlder
    - CheckingEnds
    - Witness
  broke: []
  unchecked: []
---
# See and fix each agent's program in Settings

Nessa runs the agent programs installed where its gateway runs. When one is
missing, too old, blocked, hidden behind an older copy or unusable, the person
needs to see why and what to run, without Nessa running anything for them.
Settings › Connections › Agents lists every agent with its status; a row opens
a dialog with the facts, the catalog's command to copy, Check again, and a way
to point the gateway at another copy.

## Who owns what

| Fact | Owner | How the window learns it |
| --- | --- | --- |
| Each agent's status, path, version and generation | the gateway's `HostRuntimes` ([runtime status](../../gateway/agent-runtimes/agent-runtime-status.md)) | the `runtimes` of every `agents.list` answer and `agents.listed` frame |
| The install and update command text | the gateway's catalog snapshot (`runtimes.json` display commands) | the same status, `installCommand` / `updateCommand`; the window only copies it |
| The listing a gateway source holds | `gateway-source.ts` `holdAgents` ([catalog follow](catalog-follow.md)) | it emits a `runtimes` workspace update for every listing it keeps; the multi-gateway source names the gateway |
| The statuses the window holds per gateway | the workspace store, `runtimes[gatewayId]`, written only by `runtimesListed` through `holdRuntimes` | ordered by `(gatewayEpoch, generation)` per agent |
| Whether a row is "Checking" | the Agents tab (`runtime-checks.ts`) while it is open | the command's answer and the statuses the store holds |
| Whether a path may be pinned | the gateway (`agents.setExecutablePath` validates it on its own computer) | the command's refusal and reason |

```mermaid
stateDiagram-v2
    [*] --> Shown: listing held / show each status
    Shown --> Asking: Check again or pin / send command, remember the epoch held
    Asking --> Shown: refused / show why
    Asking --> Waiting: answered [status not yet at that generation]
    Asking --> Shown: answered [status already there, or from a process already replaced]
    Waiting --> Shown: status at or after the generation held
    Waiting --> Shown: window moves to another gateway process
    Shown --> Shown: older status of the same process / keep the newer
```

## The order of statuses

Every status carries the gateway's `gatewayEpoch` and the agent's
`generation`. The store keeps, per gateway, the statuses of one process: a
listing from another epoch replaces them all, and within one epoch each agent
keeps the status with the higher generation. A read of `agents.list` can land
after later frames; it never moves an agent backwards. The gateway source
keeps a read only when nothing was written since it was asked and drops one
from a connection that has since dropped ([catalog follow](catalog-follow.md)).

## Checking

Check again (one agent from its dialog, every agent from the tab's header) and
a pin (Use newer copy, a chosen or typed path, Find it automatically instead)
are commands under `runtime.manage`. The row says "Checking" from the press.
The answer names the generation the command started for each agent (a pin's
answer, its status's generation):

- from the process the window holds: the row waits until that agent's status
  reaches the generation, unless it already has;
- from another process while the window still holds the process it pressed in:
  the gateway restarted and answered from its new process, whose first listing
  is on its way, so the row waits for it;
- otherwise the window has already moved past the process that answered, and
  the row stops checking.

A refusal stops checking and shows why: Re-check budget spent (with the wait),
the path's reason, a managed gateway, not an admin, the pin not saved, or the
gateway not reached. The copy button writes the catalog's command to the
clipboard; nothing in the window runs it.

## Where the program is chosen

In the desktop app on macOS and Windows the system's file picker chooses a
program (`choose_agent_program`); the path is only a choice, and the gateway
validates it before storing anything. On Linux, and in a browser window of a
gateway on another computer, the path is typed and the gateway answers.

## Rules (checked by DesktopAgentRuntimes)

| Rule | Invariant |
| --- | --- |
| RUNUPD-021 A row that stopped checking shows a status at or after the generation its command started, unless that gateway process has gone | `DoneMeansSeen` |
| RUNUPD-010 Once every frame has arrived the window holds what the gateway publishes now, across a restart | `HeldCurrent` |
| RUNUPD-021 An older status never replaces a newer one in one process | `NeverOlder` |
| A Re-check always ends | `CheckingEnds` |

Bounds: one agent, two gateway processes, two generations a process, one
press, one read in flight. A restart drops the connection's frames, its
unanswered requests (heard as errors) and a read answered on it. Probes:
`scripts/state-docs/probes/desktop-agent-runtimes.mjs` (six controls, each
breaking its rule, and three witnesses).

## Evidence

[Model tests](../../../../../src/desktop/workspace/model/agent-runtimes.test.ts),
[check tests](../../../../../src/desktop/settings/model/runtime-checks.test.ts),
[tab tests](../../../../../src/desktop/settings/ui/agent-runtimes-tab.test.tsx)
and the eval story `runupd-agents-tab` (an outdated program shows its update
command, Check again waits for its generation, a refused pin says why).
