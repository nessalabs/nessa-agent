# Feature: Remote SSH host gateways

## User intent

From [remote-operation.md](../../../docs/state/services/host/remote/remote-operation.md): Settings › Devices shows registered SSH hosts connected through the app's held forward without exposing stored credentials, leaves the connected state when the forward drops and recovers on the same port, and removes the host when Remove is clicked. Settings › Devices shows each added SSH host as a tile beside the other devices, and Add device adds one, in Simple mode too (Saurav, 2026-12-28: "here you should give an option to add other devices ssh ones as well?").

With more than one computer connected, a person can tell which computer each project lives on and can look at one computer at a time (Saurav, 2026-12-10: grouped by computer, with a filter by machine).

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| REMOTEHOST-001 | An SSH host's page in Settings › Devices reflects connected forward state, recovers after a dropped master on the same local port, removes cleanly, and never leaks credentials in `remoteGateways.list`. | `spec-test: verification/eval/desktop/stories/remote-ssh-host.ts` |
| REMOTEHOST-002 | When no SSH hosts are configured, Add device › Computer over SSH says that `~/.ssh/config` has none left and shows no host rows. | `spec-test: verification/eval/desktop/stories/ssh-hosts-empty.ts` |
| REMOTEHOST-003 | An added SSH host shows on Settings › Devices as a tile with its connection state and Nessa version; its tile opens the host's page, which says why when the host needs adding again or could not be reached, and Remove there removes the host and returns to the device list without the tile. | `spec-test: verification/eval/desktop/stories/ssh-host-on-devices.ts` |
| REMOTEHOST-004 | With two or more computers, the Issues sidebar heads each computer's projects with its name, and a computer picker at its top shows one computer's projects and tasks or all of them. A project is on every computer it has a copy on and is headed under the one its new sessions start on; a task is on the computer that holds it, and All tasks tags each task with that computer when all computers show; the window remembers the pick and falls back to all computers when the picked one is gone. | `spec-test: verification/eval/desktop/stories/computer-filter.ts`, `src/desktop/issues/model/computers.property.test.ts` |
| REMOTEHOST-005 | Settings › Devices › Add device offers a computer over SSH in Simple and Advanced mode alike, and reads `~/.ssh/config` only once that choice is opened. | `src/desktop/devices/ui/ssh-hosts.test.tsx` |

## Scenarios

- `remote-ssh-host-connects-recovers-and-removes-in-devices-settings` (`REMOTEHOST-001`): open Settings › Devices, open the host's tile, verify `[data-ssh-host-page="box"]` shows Connected and its open action, emit a reconnecting forward drop followed by a generation-2 recovery on the same port, then click Remove and verify the page closes and registration clears.
- `ssh-hosts-empty-state-shows-config-note` (`REMOTEHOST-002`): open Settings › Devices › Add device › Computer over SSH with empty `remoteGateways.list` and `ssh_host_run` hosts, verify `"No hosts left in ~/.ssh/config."` renders and zero `[data-ssh-host]` rows exist.
- `ssh-host-shows-on-devices-opens-its-page-and-removes` (`REMOTEHOST-003`): open Settings › Devices in Simple mode with one registered host `box` whose forward is connected, verify `[data-devices-ssh-host="box"]` is `connected` and names Nessa 0.0.3, open it, verify the host page's Open action, click Remove and verify the list returns without the tile and registration clears.
- `issues-sidebar-groups-projects-by-computer-and-filters-one` (`REMOTEHOST-004`): with the local gateway and an SSH host `dev-desktop` connected, the Issues sidebar shows `This Mac` and `dev-desktop` headings over the project each has and All tasks lists each computer's task tagged with its name; choosing `dev-desktop` in the picker leaves one `Projects` group and only dev-desktop's task, untagged, titles Tasks `on dev-desktop`, survives a reload, and `All computers` groups both again.
