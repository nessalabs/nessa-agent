# Feature: Remote SSH host gateways

## User intent

From [remote-operation.md](../../../docs/state/services/host/remote/remote-operation.md): Settings › Connections › Gateways › SSH hosts shows registered SSH hosts connected through the app's held forward without exposing stored credentials, leaves the connected state when the forward drops and recovers on the same port, and removes the host when Remove is clicked.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| REMOTEHOST-001 | An SSH host row in Gateways settings reflects connected forward state, recovers after a dropped master on the same local port, removes cleanly, and never leaks credentials in `remote.list`. | `spec-test: verification/eval/desktop/stories/remote-ssh-host.ts` |
| REMOTEHOST-002 | When no SSH hosts are configured, Gateways settings displays the empty `~/.ssh/config` guidance note and zero host rows. | `spec-test: verification/eval/desktop/stories/ssh-hosts-empty.ts` |

## Scenarios

- `remote-ssh-host-connects-recovers-and-removes-in-gateways-settings` (`REMOTEHOST-001`): open Settings › Connections › Gateways, verify `[data-ssh-host="box"]` shows Connected and its open action, emit a reconnecting forward drop followed by a generation-2 recovery on the same port, then click Remove and verify the row detaches and registration clears.
- `ssh-hosts-empty-state-shows-config-note` (`REMOTEHOST-002`): open Settings › Connections › Gateways with empty `remote.list` and `ssh_host_run` hosts, verify `"No hosts in your ~/.ssh/config"` renders and zero `[data-ssh-host]` rows exist.
