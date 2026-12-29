# Feature: Devices holds machines and phones, nothing else

## User intent

Teams are not devices, and a connected cloud account is not one either: teams live in Settings › Teams and accounts in Settings › Accounts (Saurav, 2026-12-28: "I only see join an organization, and it's a card that shows up in a devices list", "we can already connect to phones via settings"). What is left of the Devices view in the sidebar says how busy each machine is: "I just want to see the total memory and disk uses and such" (Saurav, 2026-12-28). Settings › Devices is where a machine or a phone is added and managed.

Sources:

- [Devices dashboard state](../../../docs/state/services/desktop/workspace/devices-dashboard.md)
- [Workspaces](./workspaces.md) (what a team is, and Settings › Teams)
- Mock: claude.ai/artifact/6JE2sVcgB2a2HHzD6HxPFG

## Requirements

- **DEVICELIST-001**: Settings › Devices lists the person's machines (this Mac first, then each computer added over SSH) and phones. It holds no team, no cloud account and no AWS setup, and Add device offers a gateway, a phone and a computer over SSH, each only where this window can add one. Opening the setting for phones, by search or from the Share dialog, lands on the phones page inside it, and choosing Devices in the sidebar of Settings goes back to the list. When a page opens, keyboard focus goes to its title; when it closes, back to what opened it.
  Required scenarios: machines-and-phones-only, add-offers-no-team-or-cloud, phones-setting-opens-the-phones-page, pages-keep-the-keyboard, devices-holds-machines-and-phones-only
- **DEVICELIST-002**: Places › Devices shows one card for each machine this window knows, this Mac first and never a team's gateway, with its CPU, memory and disk as that machine's own gateway last answered. A machine that is not connected shows its state and no numbers, and is not asked. A connected machine whose last read failed, this Mac included, says "Not answering" and shows no old numbers. A machine's numbers go when it stops being connected, and an answer asked for before that is dropped. A machine that does not answer keeps nobody waiting: each machine is read on its own, one read at a time. Manage opens Settings › Devices.
  Required scenarios: machines-not-teams, numbers-per-machine, numbers-only-while-connected, offline-machine-is-not-asked, a-slow-machine-holds-nobody, a-silent-machine-is-said, a-late-answer-is-dropped

## Scenarios

- `devices-holds-machines-and-phones-only` (`DEVICELIST-001`, eval story `verification/eval/desktop/stories/devices-machines-and-phones.ts`): with Boat and Agent37 connected, open Places › Devices and verify this Mac's CPU, memory and disk; press Manage, verify Settings › Devices shows this Mac and names no cloud, AWS or team, and that Add device offers a phone and neither an organization nor a cloud.
- The other scenarios are tagged in `src/desktop/devices/ui/devices-view.test.tsx`, `src/desktop/devices/ui/machines-view.test.tsx` and `src/desktop/devices/model/machines.test.ts`.

## Accepted limits

- A machine added by its address is on Places › Devices and is still managed on Settings › Gateways until that page's actions move to Settings › Devices ([#3185](https://github.com/nessalabs/nessa-agent/issues/3185), part 4).
- One failed read is enough to say "Not answering"; the next read, five seconds later, takes it back.

## State

The cards are a pure function of the gateway registry's snapshots and the last read of each machine (`machinesOf` in `src/desktop/devices/model/machines.ts`). The registry owns which machines there are and whether each is connected. The view owns only the last read of each and which reads are out.
