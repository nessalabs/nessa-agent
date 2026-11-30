# Cloud previews

Acceptance criteria for [#1563](https://github.com/nessalabs/nessa-agent/issues/1563).
The [runtime design](../../docs/design/runtime-architecture.md#previews-a-port-not-a-file)
defines which services a preview can expose and when a forward ends.

## Related issue

- [Runtime roles and execution leases](../../docs/adr/todo/252-runtime-roles-and-execution-leases.md)

## Requirements

- **PREVIEW-001**: Opening a cloud conversation's preview displays its VM's loopback HTTP service in a browser pane beside that conversation.
- **PREVIEW-002**: Open in browser displays the same service at exactly the same laptop loopback URL, including the current path, query and fragment.
- **PREVIEW-003**: WebSocket upgrades and server-sent events reach clients through the forward while the preview is open.
- **PREVIEW-004**: An explicit close or the end of the lease closes active streams and releases the laptop listener.
- **PREVIEW-005**: Opening a port outside the conversation's process scope is refused without publishing a URL.
- **PREVIEW-006**: Content served in the preview cannot invoke desktop commands or navigate the privileged Nessa page.
- **PREVIEW-007**: Concurrent opens of one conversation port return the same working URL, even when the matching port on the laptop is occupied.

## Live verification

The cloud test uses a disposable Linux VM, a macOS desktop development build and the OS-registered browser. On the VM, build `nessa-server` from the same checkout and start `node verification/desktop/scripts/cloud-preview/boat-gateway.mjs`. The scripted ACP harness hosts its HTTP, SSE and WebSocket fixture on VM loopback. Forward only the gateway connection to the laptop with `boat forward <sandbox> --remote 38162 --local 38162`. Copy the fixture's `/tmp/nessa-preview-owner.token` into a private temporary file on the laptop.

With the desktop unlocked, run the pinned spec-test command from this checkout:

```sh
NESSA_PREVIEW_GATEWAY=ws://127.0.0.1:38162 \
NESSA_PREVIEW_TOKEN_FILE=/path/to/private/token \
NESSA_VERIFY_NATIVE_BROWSER=1 just specs
```

The driver reserves laptop port 38163 to force a collision, selects a remote conversation, opens two Nessa tabs, closes each, and reopens the service in Nessa and the default browser. The fixture records each browser’s URL and a per-run page marker. Deleting the conversation must end the WebSocket, SSE stream and listener. Set `NESSA_CLOUD_PREVIEW_SCREENSHOT` to a file path to capture and check the painted pane. For a desktop-free transport check, use the same gateway and token variables with `pnpm exec tsx verification/desktop/scripts/cloud-preview/native.mjs --transport-only`.
