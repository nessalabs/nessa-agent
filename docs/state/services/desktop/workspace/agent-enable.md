---
id: desktop-agent-enable
title: Enable a catalog agent in Settings
kind: statechart
status: implemented
parent: desktop-workspace
summary: A catalog agent this gateway has not enabled shows in Settings ›
  Connections › Agents as "Not enabled". Its dialog shows the command it starts
  with; Enable names that launch's digest, and the dialog says "Enabling…" until
  the window holds a description at or after the snapshot the enable was applied
  in. A launch that changed is refused and shown again.
sources:
  - docs/state/tla/services/desktop/workspace/DesktopAgentEnable.tla
  - src/onboarding/model/onboarding.ts
  - src/onboarding/adapters/agents.ts
  - src/desktop/settings/adapters/described-agents.ts
  - src/desktop/workspace/adapters/gateway/gateway-source.ts
  - src/desktop/settings/model/catalog-enable.ts
  - src/desktop/settings/adapters/agent-runtimes-gateway.ts
  - src/desktop/settings/ui/agent-runtimes-provider.tsx
  - src/desktop/settings/ui/agent-runtimes-tab.tsx
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/DesktopAgentEnable.tla
  config: tla/services/desktop/workspace/DesktopAgentEnable.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-12T04:29:36.183Z
  config: tla/services/desktop/workspace/DesktopAgentEnable.cfg
  modelDigest: b2162414e6c3af6c1473853a31f172d56f23c358dc135860373b655c9e51b41a
  states: 344
  held:
    - TypeOK
    - NeverOlder
    - DoneMeansSeen
    - HeldCurrent
    - EnableOnlyShown
    - EnablingEnds
    - Witness
  broke: []
  unchecked: []
---
# Enable a catalog agent in Settings

A gateway's catalog can list `standard-acp` agents that no build compiles.
One runs on a host only while an admin's enablement names its current launch
([agent registry](../../gateway/agent-runtimes/agent-registry.md), AGENT-037).
The window lets an admin do that from the same Agents tab that shows every
agent's program.

## Who owns what

| Fact | Owner | How the window learns it |
| --- | --- | --- |
| Which agents exist, each one's launch (program, arguments, digest) and whether it is enabled | the gateway's catalog snapshot and enablement store | `agents.listDetails`, kept by that gateway's agent registry (`onboarding.ts` `createAgentDescriptions`), ordered by `(gatewayEpoch, snapshotId)` |
| That a newer snapshot exists | the gateway's publish | `agents.follow`, held by `gateway-source.ts` `holdAgents` and told to `learnAgentsFrom` (`onboarding/adapters/agents.ts`), which reads `agents.listDetails` again when the listing is newer than the description held |
| Whether the enable is allowed | Cedar `agents.manage` on the gateway | the command's answer; a refusal `not_allowed` turns the dialog into the member view |
| Whether a dialog says "Enabling…" | `AgentRuntimesProvider` (`catalog-enable.ts`), for the whole window | the command's answer and the description the registry holds |

```mermaid
stateDiagram-v2
    [*] --> Offered: description holds the agent, not enabled
    Offered --> Asking: Enable / send the shown launch's digest
    Asking --> Offered: refused launch_changed / show the new command and why
    Asking --> Offered: refused otherwise / say why
    Asking --> Waiting: applied [description older than its snapshot]
    Asking --> Enabled: applied [description already there, or from a process already replaced]
    Waiting --> Enabled: description at or after the snapshot
    Waiting --> Enabled: description from another gateway process / show what it says
    Enabled --> Offered: Turn off, or the catalog changes the launch
```

## The order of descriptions

Every description answer carries `gatewayEpoch` and `snapshotId`. The
registry keeps an answer only when it is from another process or a later
snapshot; an older read that lands after a newer one is dropped. A listing
frame with a newer snapshot makes `learnAgentsFrom` read describe again, so
once every frame and read has arrived the window shows the catalog's launch
now and whether it is enabled. `learnAgentsFrom` is the one reader of `agents.listDetails`, and each gateway the window is connected to has its own reader and registry (`windowAgents` for this Mac, `describedAgentsByGateway` for the rest), so everything on this page holds for the environment Settings shows. A reader is started when its environment is first shown, follows it across reconnects, and stops when the environment is removed. For each one: one read at a time per client, an answer from a client it has since replaced is dropped, and a failed read is asked again with backoff while the description is behind the newest listing or none came from the current client yet. The panel surface (`src/composition/dependencies.ts`) follows no listings (`neverListed`) and keeps the description read when its client connected. It assumes the gateway answers describe at or after the snapshot it last listed, so it asks once per listing; a reader keeps the last client it was given until another is adopted.

## Enabling

The dialog shows the command the launch starts (`program` and `arguments`
from the description) and Enable sends `agents.setEnabled` with that
launch's `launchDigest`. The gateway enables it only while that digest is
the catalog's launch; otherwise it answers `launch_changed`, stores nothing,
and the dialog says the command changed while the next description shows
the new one. An applied enable is a publish: its answer names the snapshot,
and the dialog says "Enabling…" until the registry holds a description at or
after it. A member who is not an admin is refused `not_allowed`; the dialog
then says only an admin can enable it. Turn off sends `enabled: false`.

## Rules (checked by DesktopAgentEnable)

| Rule | Invariant |
| --- | --- |
| AGENT-042 An older description never replaces a newer one in one process | `NeverOlder` |
| AGENT-042 "Enabling…" ends only once a description at or after the applied snapshot is held, unless that process has gone | `DoneMeansSeen` |
| AGENT-042 Once every frame and read has arrived, the window shows the current launch and enablement, across a restart | `HeldCurrent` |
| AGENT-037 The gateway only keeps a launch the window showed when Enable was pressed | `EnableOnlyShown` |
| An Enable always ends | `EnablingEnds` |

Bounds: one agent whose launch the catalog changes once, two gateway processes, three snapshots
a process, one press, two reads in flight. Listing frames arrive in order, so the model lets the window read describe whenever the gateway has published past what it holds. A restart drops reads and
requests on the connection (each lost request heard as an error) and keeps
the enablement store. Probes:
`scripts/state-docs/probes/desktop-agent-enable.mjs` (five controls, each
breaking its rule, and two witnesses).

## Evidence

[Registry tests](../../../../../src/onboarding/model/onboarding.test.ts),
[reader tests for other environments](../../../../../src/desktop/settings/adapters/described-agents.test.ts),
[enable model tests](../../../../../src/desktop/settings/model/catalog-enable.test.ts),
[tab tests](../../../../../src/desktop/settings/ui/agent-runtimes-tab.test.tsx)
and the eval story
[`registry-enable-from-settings`](../../../../../verification/eval/desktop/stories/registry-enable-from-settings.ts).
