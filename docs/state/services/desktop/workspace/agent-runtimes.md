---
id: desktop-agent-runtimes
title: See and fix each agent's program in Settings
kind: statechart
status: implemented
parent: desktop-workspace
summary: Settings › Connections › Agents shows each agent's runtime status as
  the window's gateway publishes it, with the catalog's install or update
  command to copy. Re-check and a pinned path are commands; the row says
  "Checking" from the press until the settled status of the generation the
  command started arrives, and an older status never replaces a newer one.
  Update has the gateway update one agent or all of them.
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
  date: 2026-12-23T11:42:21.634Z
  config: tla/services/desktop/workspace/DesktopAgentRuntimes.cfg
  modelDigest: 745c5c37ac5b50d05197325ae048bf77c4b7daf49b651a6b95beae2cbb98a63e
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
needs to see why and to fix it, with one press where Nessa can do it.
Settings › Connections › Agents lists every agent with its status; a row opens
a dialog with the facts, Update, or the catalog's command to copy where Nessa can't update it, Check again, and a way
to point the gateway at another copy.
Rows show status as an icon, with the word only for a problem. A catalog
agent nobody enabled shows as not enabled and opens the
[enable dialog](agent-enable.md) instead.

## Who owns what

| Fact | Owner | How the window learns it |
| --- | --- | --- |
| Each agent's status, path, version and generation | the gateway's `HostRuntimes` ([runtime status](../../gateway/agent-runtimes/agent-runtime-status.md)) | the `runtimes` of every `agents.list` answer and change of `agents.follow` |
| The install and update command text | the gateway's catalog snapshot (`runtimes.json` display commands) | the same status, `installCommand` / `updateCommand`; the window only copies it |
| The listing a gateway source holds | `gateway-source.ts` `holdAgents` ([catalog follow](catalog-follow.md)) | it emits a `runtimes` workspace update for a listing it keeps when the epoch or a status changed, and replays the held one to a late listener; the multi-gateway source names the gateway |
| The statuses the window holds per gateway | the workspace store, `runtimes[gatewayId]`, written only by `runtimesListed` through `holdRuntimes` | ordered by `(gatewayEpoch, generation, settled)` per agent |
| Whether a row is "Checking" | `AgentRuntimesProvider` (`runtime-checks.ts`), mounted for the whole window, so it survives closing Settings | the command's answer and the statuses the store holds |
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
`generation`. A generation starts as `resolving` and settles once, on the
same generation, when its probe ends. The store keeps, per gateway, the
statuses of one process: a listing from another epoch replaces them all, and
within one epoch each agent keeps the later status by generation, then a
settled status over a `resolving` one of the same generation. A read of `agents.list` can land
after later frames; it never moves an agent backwards. The gateway source
keeps a read only when nothing was written since it was asked and drops one
from a connection that has since dropped ([catalog follow](catalog-follow.md)).

## Checking

Check again (one agent from its dialog, every agent from Refresh beside the title) and
a pin (Use newer copy, a chosen or typed path, Find it automatically instead)
are commands under `agents.manage`. The row says "Checking" from the press.
The answer names the generation the command started for each agent (a pin's
answer, its status's generation):

- from the process the window holds: the row waits until that agent holds
  the generation's settled status or a later one, unless it already does;
- from another process while the window still holds the process it pressed in:
  the gateway restarted and answered from its new process, whose first listing
  is on its way, so the row waits for it;
- otherwise the window has already moved past the process that answered, and
  the row stops checking.

A refusal stops checking and shows why, mapped from the generated
`AgentRuntimeCommandErrorCode` and the gateway's own `not_allowed` and
`invalid_request`: Re-check budget spent (with the wait, until it passes), the
path's reason, a pin whose path is not a full path, a managed gateway, a gateway
that runs no agents, not an admin, the pin not saved, the gateway busy. Only a
command that got no answer says the gateway was not reached. A command is sent
only for agents that are not checking (the model's `Press`): the provider
refuses any other before sending it, and the tab's controls are off while a
row is checking. A picker that
fails opens the typed path instead. The copy button writes the catalog's command to the
clipboard and runs nothing.

## Updating

Update beside the title updates every agent, and Update in an agent's dialog
that one (`agents.updateRuntimes`,
[how an update runs](../../gateway/agent-runtimes/agent-runtime-update.md)).
The row says "Updating" from the press until the status of the generation the
answer names arrives, the same wait as Checking, and from then on for as long
as the status itself says `running`, with the word in the row. So a second window says it too, and a
window opened in the middle. Agents the answer does not name had nothing to
update and stop at once. A failed update says "Update failed" in the row and
why in the dialog, with the command to run by hand. Update is off while no
agent can be updated.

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

The model's `gen` is that order, not the wire's number: a generation's
`resolving` status and its settled one are two steps of it, and the answer
names the settled step.

Bounds: one agent, two gateway processes, two generations a process, one
press, one read in flight. A restart drops the connection's frames, its
unanswered requests (heard as errors) and a read answered on it. Probes:
`scripts/state-docs/probes/desktop-agent-runtimes.mjs` (six controls, each
breaking its rule, and three witnesses).

## Evidence

[Model tests](../../../../../src/desktop/workspace/model/agent-runtimes.test.ts),
[check tests](../../../../../src/desktop/settings/model/runtime-checks.test.ts),
[tab tests](../../../../../src/desktop/settings/ui/agent-runtimes-tab.test.tsx)
and the eval stories in a real window against a local gateway:
[`runupd-agents-tab`](../../../../../verification/eval/desktop/stories/runupd-agents-tab.ts)
(one presentation per state, a refused temporary path stores nothing, a
pinned outdated program offers Update, the pin cleared),
[`runupd-agents-tab-recheck`](../../../../../verification/eval/desktop/stories/runupd-agents-tab-recheck.ts)
(Check again says "Checking" until its generation settles),
[`runupd-agents-tab-update`](../../../../../verification/eval/desktop/stories/runupd-agents-tab-update.ts)
(Update runs the program's own updater and the row ends Ready; one that fails
says so and shows the command),
[`runupd-agents-tab-picker`](../../../../../verification/eval/desktop/stories/runupd-agents-tab-picker.ts)
(under the faked desktop host the system's picker chooses the program; a
cancelled pick changes nothing) and
[`runupd-agents-tab-copy`](../../../../../verification/eval/desktop/stories/runupd-agents-tab-copy.ts)
(the copy button puts the command on the clipboard and nothing runs it).
