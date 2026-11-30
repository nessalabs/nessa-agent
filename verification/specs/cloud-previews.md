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
