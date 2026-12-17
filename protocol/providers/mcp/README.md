# Issue providers as MCP servers, version 1 (proposed)

An issue provider is an MCP server. The gateway is its client. It starts a
local provider over stdio from local configuration, or connects to a hosted
one the owner registered. GitHub is the built-in provider, used when a project
names no other. This contract replaces the [v1 pipe](../README.md), which is
deleted at the switch.

The [schema](v1.json) names each tool's input and output under
`$defs/<tool>.input` and `$defs/<tool>.output`. A provider lists every tool
below in `tools/list` with an `outputSchema`, and answers each call with
`structuredContent` that matches it. A tool error sets `isError` and carries
`$defs/failure` as its `structuredContent`. Anything else is a protocol
violation: the gateway closes the session and fails closed.

| Tool | Needs | Does |
| --- | --- | --- |
| `provider_describe` | | Says what the provider can do and which slot pages it has. |
| `provider_open` | | Attests the provider can reach one scope now. |
| `provider_changed` | `read` | Returns the next page of changes from a cursor. |
| `provider_visible` | `read` | Rechecks access and classification for one item version. |
| `provider_read` | `read` | Returns one item version's content and its `native` extras. |
| `provider_comment` | `comment` | Posts one comment for one intent. |
| `provider_react` | `react` | Sets one reaction on or off. |

**Sessions, sync and identity** keep the v1 rules: open before read, the
cursor is opaque and replayable from the last committed value, `more` must
advance, a handle is one lineage for the connection's lifetime, and a
superseded version answers `conflict`. The gateway saves pages as mirrors as
modelled in
[provider-mirror-sync](../../../docs/state/services/gateway/provider-mirror-sync.md).

**Classification.** Every successful result carries `classification`. A page
takes the most restrictive value of its items. `visible` can only tighten what
`changed` said. A failure is machine-local unless it says `shareable`.

**Content.** `provider_read` returns the whole item; the gateway refuses a
result over 1 MiB. Provider-specific extras ride in `native`: an object of at
most 64 properties and 64 KiB once serialized, stored as given and never read
by the gateway. Only the provider's own slot page reads it.

**Writes** follow
[provider-writes](../../../docs/state/services/gateway/provider-writes.md).
The gateway mints `intent` once per person's action. A comment is sent once: a
lost reply leaves its receipt unknown and the gateway never sends it again. A
reaction is idempotent, so the gateway may resend the same intent. A provider
must treat a repeated `intent` as the same action. There are no workflow,
label, title or assignee edits.

**Hints** are standard MCP notifications. The provider exposes the resource
`nessa://provider/changes` and sends `notifications/resources/updated` for it
when a scope changed; the gateway calls `provider_changed` from its last
committed cursor. A `revoked` failure from any tool fences the session.
`notifications/tools/list_changed` means describe again before the next call.

**Slots.** `provider_describe` lists slot pages as `ui://` resources. The
first slot, `issue.details`, is shown under an opened issue in the sandboxed
MCP Apps host. Its page receives `$defs/slotInput`: that one issue's shared
fields and `native`, nothing else. Calls from the page go to this provider's
own tools under Cedar. A page whose provider changed, whose source switched or
whose access ended is closed, as modelled in
[provider-slot](../../../docs/state/services/desktop/workspace/provider-slot.md).
With no slot page, the issue shows the plain card.

[vectors.json](vectors.json) holds valid and invalid values for each
definition. `scripts/providers/mcp-conformance.mjs <command> [args…]` starts a
stdio provider and checks it against this contract.
