# Feature: Web tunnel settings toggle

## User intent

From [tunnel-connectivity.md](../../../docs/state/services/gateway/tunnel-connectivity.md): Settings › Connections › Linked devices lets the person enable the web tunnel, displays the ready tunnel's public address, and turns the tunnel back off hiding the address.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| WEBTUNNEL-001 | Toggling the web tunnel on in Linked devices transitions the group to ready and shows its public address, and toggling it off returns to off and hides the address. | `spec-test: verification/eval/desktop/stories/web-tunnel.ts` |

## Scenarios

- `web-tunnel-enables-displays-address-and-turns-off` (`WEBTUNNEL-001`): open Settings › Connections › Linked devices, expand tunnel options if collapsed, toggle the web tunnel on, verify `data-tunnel-status="ready"` and `[data-tunnel-address]` shows the tunnel URL, then toggle it off and verify status returns to `"off"` with no address rendered.
