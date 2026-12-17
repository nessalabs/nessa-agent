# Issue providers as MCP servers, version 1 (proposed)

An issue provider is an MCP server and the gateway is its client. GitHub is
the built-in provider, used when a project names no other. This document and
[v1.json](v1.json) are the whole contract: nothing here depends on the
[v1 pipe](../README.md), which is deleted at the switch.

## Tools

The schema names each tool's input and output as `$defs/<tool>.input` and
`$defs/<tool>.output`.

| Tool | Needs | Does |
| --- | --- | --- |
| `provider_describe` | | Lists the provider's slot pages. |
| `provider_open` | | Attests the provider can reach one scope now, and owns that scope's capabilities. |
| `provider_changed` | `read` | Returns the next page of changes in a scope from a cursor. |
| `provider_visible` | `read` | Rechecks access and classification for one item version. |
| `provider_read` | `read` | Returns one item version's content and its `native` extras. |
| `provider_comment` | `comment` | Posts one comment for one intent. |
| `provider_react` | `react` | Sets one reaction on or off for one intent. |

A tool the scope's capabilities leave out answers `unsupported` and the
gateway does not call it.

## Connection

**Transport.** A local provider speaks MCP over stdio. A hosted provider
speaks Streamable HTTP and is registered by its owner with an issued
credential and a pinned origin. The provider supports MCP revision
`2025-06-18` or later, because the contract needs `structuredContent` and
`outputSchema`.

**Process.** The gateway starts a local provider only from local
configuration, with a cleared environment holding only the configured entries,
in a fixed working directory. The provider keeps its own upstream credentials;
the gateway never passes a person's token. No result can name a command, a URL
for the gateway to fetch, or a destination machine.

**Limits.** The gateway refuses any message over 1 MiB while reading it. A
page holds at most 100 changes. `native` holds at most 64 properties and
64 KiB once serialized. A comment body is at most 64 KiB of UTF-8. The
schema's `maxLength` counts characters, so it is only a first filter: the
gateway, and the conformance kit for what it sends, check these byte limits
themselves before a request leaves.

**Validation.** The gateway validates each result against its own copy of
this schema, never against the schema the provider lists. A provider lists
every tool in `tools/list` with this contract's input and output schemas,
with every reference resolved, so a client that validates locally can. A
result with `structuredContent` that does not match closes the session. A
tool error with a `$defs/failure` value is that failure. A tool error without
one, or a JSON-RPC error, is a machine-local `unavailable` for that call.

## Sessions and scopes

One MCP session belongs to one gateway principal, one registration and one
authority epoch. Every item tool names its scope, and a scope is used only
after `provider_open` for it succeeded in this session. The gateway opens a
scope again before each sync. `revoked` means the caller lost access to the
whole scope: from an item tool it fences that scope; from `provider_open` or
`provider_describe` it fences the session. `gone` is about one item only (it
was deleted or is no longer readable) and fences nothing. A fenced
scope's outstanding results are dropped when they arrive, by epoch, so a late
answer cannot show what access no longer allows.

**Hints.** A provider that pushes exposes the resource
`nessa://provider/changes`, declares the `resources.subscribe` capability,
and sends `notifications/resources/updated` for it when a scope changed. The
gateway subscribes after opening and calls `provider_changed` from its last
saved cursor. A push-only provider (`push` without `poll`) sends one update
after every session start, so nothing is missed across a reconnect.
`notifications/tools/list_changed` means the gateway lists tools and opens
its scopes again before the next call.

## Sync

A null cursor starts a consistent full scan of the scope as it is now: it
returns the current items, not their history. A non-null cursor resumes
exactly, and the provider must replay the same changes from any cursor it
returned. Any change made to an item after a page was returned appears in a
later page. A page with `more` true must return a new cursor. An item's
version changes whenever anything the provider returns for it changes,
reactions included. The gateway runs
one sync per scope at a time, and saves the page's mirrors, links, audit and
cursor in one transaction, conditional on the cursor it sent and the current
source version. A partial page, a crash or a failed check leaves the saved
cursor as it was.

**Classification per item.** Each put names its own classification.
The gateway saves shareable puts as mirrors and skips local-only ones, counting
them in the sync's audit record, and the cursor still advances. One restricted
issue never stops a scope. A local-only put of an item that already has a
mirror withdraws that mirror, as a removal does, in the same commit; the
mirror keeps its id in case the item becomes shareable again.

**A superseded put does not stall the scope.** If a put's content read
answers `conflict`, the gateway still applies the put's identity and address
and advances the cursor, keeping the mirror's last saved content until the
later put for the newer version. If it answers `gone`, the mirror is
withdrawn as for a local-only put. A cursor never waits on one item.

**Removal needs evidence.** A mirror closes only on an explicit `remove`, or
at the final commit of a full scan that did not put it. Until that commit,
existing mirrors stay as they are. `cursorExpired` starts a new full scan.
`rateLimited` keeps the cursor and backs off.

**Identity.** A handle is one item's lineage for the registration's lifetime,
across renames and moves. A provider whose native ids can change keeps its
own stable handles. A move between scopes is a removal from the old scope and
a put of the same handle in the new one. A new handle at an address another
handle left is a new item.

These rules are modelled in
[provider-mirror-sync](../../../docs/state/services/gateway/provider-mirror-sync.md).

## Reads

The gateway calls `provider_visible` before each read and each write.
`visible` and `read` can make an item's classification stricter than its put
said, never looser. A superseded version answers `conflict`; an item that was
deleted or is no longer readable answers `gone`; `revoked` is kept for losing
the whole scope. Every failure is machine-local unless it
says `shareable`.

An issue carries its title, body, workflow, assignees, comments, linked
review handles, reactions and its web `url`. Each reaction on an issue or a
comment gives its count and whether it is the signed-in person's own
(`mine`). Provider-specific extras ride in `native`,
saved as sent and never read by the gateway; only the provider's own slot
page reads them. A review put is not a board row: the gateway keeps it as the
target of issues' `reviewHandles` and opens it in the Changes viewer, after
checking access to both ends.

## Writes

The gateway mints one `intent` per person's action and the provider treats a
repeated intent as the same action. `version` on a write is the version the
person acted on: the provider answers `gone` if the item is gone, and does
not answer `conflict` only because the item changed since. A comment is sent
once: a lost reply leaves it unknown and the gateway never sends it again. A
reaction is sent once per toggle, one write at a time per issue or comment.
After a lost reply or a restart the gateway reads the item's `reactions`
before sending more; a late effect of the lost request changes the item's
version, so the gateway reads again. The rules are modelled in
[provider-reactions](../../../docs/state/services/gateway/provider-reactions.md). There are no
workflow, label, title or assignee edits. The comment rules are modelled in
[provider-writes](../../../docs/state/services/gateway/provider-writes.md).

## Slot pages

`provider_describe` lists slot pages as `ui://` resources. The first slot,
`issue.details`, shows under an opened issue in the sandboxed MCP Apps host.
Its page receives `$defs/slotInput`: that one issue's scope, handle, version,
shared fields and `native`, nothing else. A new version of the issue sends the
page a new input. A different provider, a switched source or ended access
closes the page.

A page can call only `provider_comment` and `provider_react`, through the
app-call path under Cedar. The gateway sets the scope, handle and version
from the slot's current input and mints the intent; the page supplies only
the body, or the target, reaction and on or off. A call is admitted only while
the page instance that asked is still shown, so a call left waiting by a closed
page never runs, even after the page reopens. The page runs with no network
access, whatever CSP the provider declares. With no slot page, the issue shows
the plain card. These rules are modelled in
[provider-slot](../../../docs/state/services/desktop/workspace/provider-slot.md).

## Checking a provider

[vectors.json](vectors.json) holds valid and invalid values for each
definition. `scripts/providers/mcp-conformance.mjs --scope <scope> --
<command> [args…]` starts a stdio provider and checks it against this
contract. A provider passes only when every check it owes actually ran: with
the `read` capability, a scan that cannot finish, or a cursor replay that
fails, is a failed check, not a skipped one. The kit reads at most 64 scan
pages by default (`--max-scan-pages` raises it); a scope larger than that is
reported as inconclusive, not as a contract failure. So is a check the
provider could not answer because an item changed or vanished meanwhile
(`conflict`, `gone`), because a returned cursor expired (`cursorExpired`), or
because it was throttled (`rateLimited`).
