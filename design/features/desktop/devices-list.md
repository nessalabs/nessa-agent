# Feature: Devices holds machines and phones, nothing else

## User intent

Teams are not devices, and a connected cloud account is not one either: teams live in Settings › Teams and accounts in Settings › Accounts (Saurav, 2026-12-28: "I only see join an organization, and it's a card that shows up in a devices list", "we can already connect to phones via settings"). What is left of the Devices view in the sidebar says how busy each machine is: "I just want to see the total memory and disk uses and such" (Saurav, 2026-12-28). Settings › Devices is where a machine or a phone is added and managed.

Sources:

- [Devices dashboard state](../../../docs/state/services/desktop/workspace/devices-dashboard.md)
- [Workspaces](./workspaces.md) (what a team is, and Settings › Teams)
- Mock: claude.ai/artifact/6JE2sVcgB2a2HHzD6HxPFG

## Requirements

- **DEVICELIST-001**: Settings › Devices lists the person's machines (this Mac first, then each computer added over SSH) and phones, and below them its servers and cloud boxes (DEVICELIST-003). It holds no team, no cloud account and no AWS setup, and Add device offers a gateway, a phone, a computer over SSH and a server by its address, each only where this window can add one. Opening the setting for phones, by search or from the Share dialog, lands on the phones page inside it, and choosing Devices in the sidebar of Settings goes back to the list. When a page opens, keyboard focus goes to its title; when it closes, back to what opened it.
  Required scenarios: machines-and-phones-only, add-offers-no-team-or-cloud, phones-setting-opens-the-phones-page, pages-keep-the-keyboard, devices-holds-machines-and-phones-only
- **DEVICELIST-002**: Places › Devices shows one card for each machine this window knows, this Mac first and never a team's gateway, with its CPU, memory and disk as that machine's own gateway last answered. A machine that is not connected shows its state and no numbers, and is not asked. A connected machine whose last read failed, this Mac included, says "Not answering" and shows no old numbers. A machine's numbers go when it stops being connected, and an answer asked for before that is dropped. A machine that does not answer keeps nobody waiting: each machine is read on its own, one read at a time. Manage opens Settings › Devices.
  Required scenarios: machines-not-teams, numbers-per-machine, numbers-only-while-connected, offline-machine-is-not-asked, a-slow-machine-holds-nobody, a-silent-machine-is-said, a-late-answer-is-dropped
- **DEVICELIST-003**: Settings › Devices lists every server reached by its address and every cloud box this person has, connected to this window or not, and is the one place that manages them: Reconnect and Remove for a server; Wake, Sleep, Try again, Remove and Delete for a box, each only where it applies. It never lists a team's gateway. Deleting a box asks first. Machines found on a connected cloud account that Nessa can't place stay listed, and a list that could not be read is said, because either may cost money. A box stays on the list when its gateway is also a team. The group is not drawn while there is nothing in it, and it comes with the rest of the page, or after three seconds when this Mac's Nessa has not answered by then. Computers added over SSH come at the same moment, because this page is the only place to open or remove them.
  Required scenarios: a-server-connects-again-and-goes, servers-without-an-answer, ssh-hosts-without-an-answer, cloudbox-gateways-clean-before-creation, what-costs-money-stays-on-the-screen
- **DEVICELIST-004**: Add device › Server by address connects a machine that already runs Nessa, from its name, address and credential. A refusal is said in the dialog, which stays open; closing it forgets what was typed. Servers are listed and can be connected while this Mac's own Nessa is away.
  Required scenarios: connects-by-address, servers-without-this-mac

## Scenarios

- `devices-holds-machines-and-phones-only` (`DEVICELIST-001`, eval story `verification/eval/desktop/stories/devices-machines-and-phones.ts`): with Boat and Agent37 connected, open Places › Devices and verify this Mac's CPU, memory and disk; press Manage, verify Settings › Devices shows this Mac and names no cloud, AWS or team, and that Add device offers a phone and neither an organization nor a cloud.
- DEVICELIST-003 and 004 are tagged in `src/desktop/devices/ui/servers.test.tsx`, `src/desktop/devices/ui/ssh-hosts.test.tsx` and `src/desktop/devices/ui/connect-server.test.tsx`; its stories are `verification/eval/desktop/stories/cloudbox-gateways.ts` (CLOUDBOX-001) and `cloud-box-costs-stay-seen.ts` (BOXMACHINE-010).
- The other scenarios are tagged in `src/desktop/devices/ui/devices-view.test.tsx`, `src/desktop/devices/ui/machines-view.test.tsx` and `src/desktop/devices/model/machines.test.ts`.

## Accepted limits

- One failed read is enough to say "Not answering"; the next read, five seconds later, takes it back.

## State

The cards are a pure function of the gateway registry's snapshots and the last read of each machine (`machinesOf` in `src/desktop/devices/model/machines.ts`). The registry owns which machines there are and whether each is connected. The view owns only the last read of each and which reads are out.
