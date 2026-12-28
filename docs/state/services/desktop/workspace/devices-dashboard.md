---
id: desktop-devices-dashboard
title: Inspect devices and add a computer
kind: statechart
status: implemented
summary: The devices page polls gateway evidence while mounted and keeps stale
  hub information explicitly.
parent: desktop-workspace
sources:
  - src/desktop/devices/ui/devices-view.tsx
  - src/desktop/devices/ui/devices-view.test.tsx
  - src/desktop/devices/adapters/devices-gateway.ts
  - src/desktop/devices/model/devices.ts
  - src/desktop/devices/model/newest-read.ts
  - src/desktop/devices/ui/ssh-hosts.tsx
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/devices-dashboard.tla
  config: tla/services/desktop/workspace/devices-dashboard.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-11-03T03:27:49.829Z
  config: tla/services/desktop/workspace/devices-dashboard.cfg
  modelDigest: 3bb525bbe3f889010202a3486a82e872a426b327186657bfbf846f7beb50d4cf
  states: 16
  held:
    - NoRetiredPublication
    - HubEvidence
  broke: []
  unchecked: []
---
# Inspect devices and add a computer

Devices lists the hub, worker computers, connected clouds and linked clients. A cloud has a tile only while its last read says connected; a disconnected, locked or unreadable cloud has none (locked means the vault cannot be read, not that a connection is saved) and is reached from Add device › Cloud, which offers every cloud (`cloudListed` in `devices/model/devices.ts`, rule `DEVICELIST-001`). Each poll reads device, cloud and linked evidence together. A failed device list retains the preceding hub and worker cards with an unreachable indication; failed cloud or linked reads instead yield absent evidence. Closing the page cancels its timer and discards late read completion. Polls may overlap, so each read of a mount is numbered when it is asked (`devices/model/newest-read.ts`) and one that a later read overtook is dropped. The phones waiting to be let in also arrive as pushes, numbered in the same order: a read asked before a push does not replace what the push said, and the snapshot handed over on opening counts as older than the first read. Checked by `devices-view.test.tsx` and `newest-read.test.ts`.

Workers show online, draining or offline evidence and resource usage. Offline cards omit usage and count no live agents. Add computer supplies connection instructions; cloud settings reuse Boat connection fields and linked-client setup reuses [linked devices](linked-devices.md). These displays do not allocate a worker or establish authorization. The gateway remains authoritative.

Added SSH hosts show as tiles beside the other devices. They are not read by the page's poll: the page subscribes to the window's one SSH hosts controller (`workspace/application/ssh-hosts.ts`, the same owner Settings › Gateways reads), and every action on a host's page (Open, Retry, Update, Remove, Add) is a press on that controller, so the page keeps no host state of its own. A host that needs sign-in shows `CommandTerminal` (`workspace/ui/terminals/command-terminal.tsx`), the window's one way to run a command for the person: a pill that opens a shell on this machine's gateway, types the command, and shows it in a peek over the page; closing the peek ends that shell and presses what the row's `afterSignIn` names (Retry for an added host, Add for one whose add needed sign-in). A failed try is not printed on the page: the controller hands it to the window's toast store, which raises one card in the bottom-right corner naming the host and the short reason, with the full reason behind copy ([failure toasts](../failure-toasts.md)). Settings › Gateways uses the same terminal and the same toasts. Add device › SSH host shows only where adding SSH hosts is on (Advanced), and only then does the page list `~/.ssh/config`; it lists the hosts not yet added and opens the host's page once the controller reports it added. Remove returns to the list once the controller reports the host no longer added. Checked by `src/desktop/devices/ui/ssh-hosts.test.tsx` and the `REMOTEHOST-003` eval story.

```mermaid
stateDiagram-v2
 [*] --> Reading
 Reading --> Displayed: Poll answers / project each result
 Displayed --> Displayed: List fails / retain cards and show unreachable
 Displayed --> Displayed: Poll succeeds / replace cards
 Reading --> Closed: Unmount / cancel timer
 Displayed --> Closed: Unmount / cancel timer
```

## Bounded rule model

One mounted read demonstrates retention on list failure and refusal to publish after unmount. Repeated overlapping polls and separate cloud/linked failure values are explicitly excluded. The order of reads and pushes is not modeled; the tests named above cover it. The model checks design safety, not the implementation. It asserts no liveness and abstracts transport timing into nondeterministic completion order. Regression sources are evidence of intended behavior; this documentation change does not claim their execution.

## Model coverage

Disposition: direct model. The bounded rule model section names the modeled owner slice and finite abstraction.

Excluded: All exclusions stated in the owning Bounded rule model section remain outside verification.

Source review scope: owner entry points and relevant regression declarations were inventoried against frozen source `77a6b620af4d94b234294f6d273fd74b3dfb44c7`. Existing source checkpoints are retained where this was a partial review. A model result establishes bounded design safety only. Browser appearance and interaction were not checked. The SSH hosts paragraph was reviewed against `6245508a39a74f03f86dae1a1765c01cb307ce5f`. The order of reads and pushes was reviewed with the change that added it. The connected-clouds sentence was reviewed against `7032d13957d7be6249de5f3fbe12b46e3b387bf7`.

