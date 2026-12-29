---
id: desktop-devices-dashboard
title: Inspect machines and add a device
kind: statechart
status: implemented
summary: Settings › Devices polls gateway evidence while mounted and keeps
  stale hub information explicitly; the sidebar's Devices view reads each
  machine on its own.
parent: desktop-workspace
sources:
  - src/desktop/devices/ui/devices-view.tsx
  - src/desktop/devices/ui/devices-view.test.tsx
  - src/desktop/devices/ui/machines-view.tsx
  - src/desktop/devices/ui/machines-view.test.tsx
  - src/desktop/devices/model/machines.ts
  - src/desktop/devices/adapters/devices-gateway.ts
  - src/desktop/devices/model/devices.ts
  - src/desktop/devices/model/newest-read.ts
  - src/desktop/devices/ui/ssh-hosts.tsx
  - src/desktop/devices/ui/servers.tsx
  - src/desktop/devices/ui/cloud-box-rows.tsx
  - src/desktop/devices/ui/connect-server.tsx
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
# Inspect machines and add a device

There are two views. **Settings › Devices** is where a person adds and manages machines and phones. **Places › Devices** in the sidebar says how busy each machine is. Neither lists a team, a cloud account or an AWS setup (`DEVICELIST-001`): those are in Settings › Teams and Settings › Accounts.

Settings › Devices lists the hub, the computers added over SSH and the linked phones. Each poll reads the hub and the linked phones together. A failed device list retains the preceding hub with an unreachable indication; a failed linked read yields absent evidence. Leaving the page cancels its timer and discards late read completion. Polls may overlap, so each read of a mount is numbered when it is asked (`devices/model/newest-read.ts`) and one that a later read overtook is dropped. The phones waiting to be let in arrive only as pushes, and no read changes them. Checked by `devices-view.test.tsx` and `newest-read.test.ts`. Its phones page is the whole of [linked devices](linked-devices.md). A search result or a link for the phones setting opens on that page, and choosing Devices again in the sidebar of Settings returns to the list.

Below them, Settings › Devices lists servers reached by their address and cloud boxes (`DEVICELIST-003`). The servers and connected boxes come from the gateway registry; the boxes not connected to this window, and the machines Nessa can't place, come from the registry's cloud box list, read again after every action on a box and whenever a box connects or changes state. A box in both is drawn once, as the connected one. Every action is a call on the registry, and a row takes no second action while one is out. Add device › Server by address keeps its draft in the dialog only and drops it on close; an answer that comes after the page closed changes nothing (`DEVICELIST-004`). Both work while this Mac's own Nessa is away. This list and the computers added over SSH wait for the hub's first answer, at most three seconds, so they neither jump nor stay hidden behind a hub that never answers. Checked by `servers.test.tsx`, `ssh-hosts.test.tsx` and `connect-server.test.tsx`.

Places › Devices takes its machines from the gateway registry, which owns which gateways the window knows and whether each is connected; a team's gateway is not a machine. Each connected machine is asked for its own CPU, memory and disk (`machines.getOverview` on that machine's connection). A machine with a read still out is not asked again, so a slow one holds back nobody, and a machine that is not connected is not asked and shows no numbers. A failed read says "Not answering" in place of the numbers. When a machine stops being connected its numbers and any read still out are dropped, so a late answer from before it left changes nothing; the same holds when the view closes. `machinesOf` (`devices/model/machines.ts`) turns the registry's snapshots and the last read of each into the cards. Checked by `machines.test.ts` and `machines-view.test.tsx` (`DEVICELIST-002`).

These displays do not allocate a worker or establish authorization. The gateway remains authoritative.

Added SSH hosts show as tiles beside the other devices. They are not read by the page's poll: the page subscribes to the window's one SSH hosts controller (`workspace/application/ssh-hosts.ts`, the one owner of SSH hosts), and every action on a host's page (Open, Retry, Update, Remove, Add) is a press on that controller, so the page keeps no host state of its own. A host that needs sign-in shows `CommandTerminal` (`workspace/ui/terminals/command-terminal.tsx`), the window's one way to run a command for the person: a pill that opens a shell on this machine's gateway, types the command, and shows it in a peek over the page; closing the peek ends that shell and presses what the row's `afterSignIn` names (Retry for an added host, Add for one whose add needed sign-in). A failed try is not printed on the page: the controller hands it to the window's toast store, which raises one card in the bottom-right corner naming the host and the short reason, with the full reason behind copy ([failure toasts](../failure-toasts.md)). Add device › Computer over SSH is offered in Simple mode too, and only its page lists `~/.ssh/config`; it lists the hosts not yet added and opens the host's page once the controller reports it added. Remove returns to the list once the controller reports the host no longer added. Checked by `src/desktop/devices/ui/ssh-hosts.test.tsx` and the `REMOTEHOST-003` eval story.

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

One mounted read demonstrates retention on list failure and refusal to publish after unmount. Repeated overlapping polls, the separate linked failure value and the sidebar view's reads per machine are explicitly excluded. The order of reads and pushes is not modeled; the tests named above cover it. The model checks design safety, not the implementation. It asserts no liveness and abstracts transport timing into nondeterministic completion order. Regression sources are evidence of intended behavior; this documentation change does not claim their execution.

## Model coverage

Disposition: direct model. The bounded rule model section names the modeled owner slice and finite abstraction.

Excluded: All exclusions stated in the owning Bounded rule model section remain outside verification.

Source review scope: owner entry points and relevant regression declarations were inventoried against frozen source `77a6b620af4d94b234294f6d273fd74b3dfb44c7`. Existing source checkpoints are retained where this was a partial review. A model result establishes bounded design safety only. Browser appearance and interaction were not checked. The SSH hosts paragraph was reviewed against `6245508a39a74f03f86dae1a1765c01cb307ce5f`. The order of reads and pushes was reviewed with the change that added it. The two views and what each reads were reviewed with the change that split them (issue 3185). The servers and cloud boxes paragraph was reviewed with the change that moved them here from Settings › Gateways (issue 3185, part 4).

