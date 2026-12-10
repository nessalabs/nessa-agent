# Feature: Remote SSH host gateways

## User intent

From [remote-operation.md](../../../docs/state/services/host/remote/remote-operation.md): Settings › Connections › Gateways › SSH hosts shows registered SSH hosts connected through the app's held forward without exposing stored credentials, leaves the connected state when the forward drops and recovers on the same port, and removes the host when Remove is clicked. The Devices page shows each added SSH host as a tile beside the other devices, so the person need not go to Settings to see or manage it.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| REMOTEHOST-001 | An SSH host row in Gateways settings reflects connected forward state, recovers after a dropped master on the same local port, removes cleanly, and never leaks credentials in `remote.list`. | `spec-test: verification/eval/desktop/stories/remote-ssh-host.ts` |
| REMOTEHOST-002 | When no SSH hosts are configured, Gateways settings displays the empty `~/.ssh/config` guidance note and zero host rows. | `spec-test: verification/eval/desktop/stories/ssh-hosts-empty.ts` |
| REMOTEHOST-003 | An added SSH host shows on the Devices page as a tile with its connection state and Nessa version; its tile opens the host's page, and Remove there removes the host and returns to the device list without the tile. | `spec-test: verification/eval/desktop/stories/ssh-host-on-devices.ts` |

## Scenarios

- `remote-ssh-host-connects-recovers-and-removes-in-gateways-settings` (`REMOTEHOST-001`): open Settings › Connections › Gateways, verify `[data-ssh-host="box"]` shows Connected and its open action, emit a reconnecting forward drop followed by a generation-2 recovery on the same port, then click Remove and verify the row detaches and registration clears.
- `ssh-hosts-empty-state-shows-config-note` (`REMOTEHOST-002`): open Settings › Connections › Gateways with empty `remote.list` and `ssh_host_run` hosts, verify `"No hosts in your ~/.ssh/config"` renders and zero `[data-ssh-host]` rows exist.
- `ssh-host-shows-on-devices-opens-its-page-and-removes` (`REMOTEHOST-003`): open Places › Devices with one registered host `box` whose forward is connected, verify `[data-devices-ssh-host="box"]` is `connected` and names Nessa 0.0.3, open it, verify the host page's Open action, click Remove and verify the list returns without the tile and registration clears.
