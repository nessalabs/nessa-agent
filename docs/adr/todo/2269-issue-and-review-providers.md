# 2269. Run issue and review adapters on the credential holder's machine

- **Date:** 2026-12-14
- **Status:** proposed
- **Tracking:** [#2269](https://github.com/nessalabs/nessa-agent/issues/2269)

## Context

The board uses `IssueSources` and fenced mirror writes. Its external port
identifies a GitHub repository by number and pages by timestamp and offset.
The desktop GitHub feed also reads through its own gateway adapter. A team
with a separate review service needs both paths, including uploaded patches
that have no Git commit. Machine-bound credentials and data residency make a
generic forwarded MCP server unsuitable.

## Decision

A machine administrator registers a fixed executable, argument vector and
connection identity. The local gateway supervises the child over private stdio.
The executable handles sign-in through its own first-party UI or local identity
service. Registration accepts no credential or environment overlay. Start with
a minimal environment, no inherited gateway credentials or unrelated handles,
bounded frames, one in-flight call per channel, cancellation by closing the
channel, bounded restart backoff and a fresh handshake after each restart.
Treat stdout and stderr as confidential input. Never persist raw frames or
child diagnostics. Installing an executable is a local trust decision. A
protocol cannot confine a malicious program with independent OS network rights.

Use the [v1 wire contract](../../../protocol/providers/README.md). The host
mints the durable issue/review ID and binds it to a connection-local lineage
handle. The adapter persists its own handle mapping if upstream lacks one.
Addresses and scopes may move and be reused. Edges use host IDs, carry both
endpoints' classification and authority, and support many issues per review.

### Host enforcement

Cedar admits connect, sync, read, export and each write against current
principal, connection and scope. Capabilities constrain callable operations.
The service fences each page, write and delivery with the current connection
generation and authority epoch. On disconnect, expired authority, lost access
or ambiguous scope, close the admission gate first, invalidate subscriptions,
queued calls and unsent messages, hide affected projections and discard
staged pages. Restart begins closed until scope access is revalidated. An
in-flight remote write may still have occurred. Reconcile its receipt under
fresh authority. A missed push is recovered by polling.

Classify the entire envelope before extracting text, identity, URLs, anchors
or filenames. Unknown classification fails closed. A value derived from mixed
inputs inherits the most restrictive class and all origin restrictions.
Disable local-only persistence. Any future cache needs a separate decision
covering machine-bound access and exclusion from backup and restore.
Local display also requires the platform proof below.
Loopback, browser origin, token ownership and gateway ownership alone are
insufficient. Require an explicit shareable projection before serialization
to any relay, paired device, backup, export, remote search, model prompt,
tool, provider write-back, notification or telemetry sink. Hold a queued projection until its
epoch is rechecked at delivery. A reclassification fences all pending sends
and hides stale derivatives. Previously delivered bytes cannot be recalled.
A provider with uncertain classification must mark the first revision local-only.

The gateway journals operation start before sync or dispatch, and outcome
including failure or uncertainty after completion. For restricted operations
retain these records only on the originating machine. Construct remote audit
from typed host-generated fields only for exportable operations. Never copy
provider strings, hashes of restricted values, cursor or payload into remote
audit. Fence audit together with checkpoint or pending mutation. Recovery
closes unfinished attempts explicitly.

### Local-only display stays disabled

**No current host qualifies.** Keep the shareable checks at the
[probe](../../../crates/nessa-gateway/src/providers/mod.rs) and every
[board exchange](../../../crates/nessa-gateway/src/providers/board.rs).
A restricted response never creates a Product result, placeholder, link,
subscription update or permission to use a different transport. An unknown
class is always refused. The following is a proposed native experiment,
not a new protocol operation or a runtime switch.

#### Why an in-process view is insufficient

The [desktop host](../../../src-tauri/src/gateway/infrastructure/selection.rs)
manages a **separate** launchd or systemd gateway. A native control inside
the desktop process would still need a trusted path to the provider supervisor
and current Cedar authority. Moving another supervisor or a copy of the grants
into the desktop would split ownership of revocation and source changes.

The [preview bridge](../../../src-tauri/src/preview_pane/bridge.rs) checks
the peer UID and token. Its [client](../../../crates/nessa-conversation-stores/src/infrastructure/browser_bridge_client.rs)
accepts a ready greeting and can reuse the stream. A disposable same-UID
listener without a window answered that greeting and received a synthetic
browser request. This establishes no viewer identity. A window label, signed
binary, local socket, device credential or loopback origin alone also fails
to prove where the pixels go. The [desktop webview](../../../src-tauri/capabilities/desktop.json)
can emit events and write to the clipboard. It is outside this boundary.

#### Missing platform primitive

Start on one isolated signed macOS test build with **no provider data**.
The platform must bind the live gateway and an isolated native rendering
surface to one local login session. Evaluate a dedicated OS connection
with kernel-supplied peer identity and mutual code-signing checks. Neither
an XPC connection nor a signature alone proves display confinement.
Require all of the following before admitting even one item.

- The OS identifies both running instances and the active physical console.
  The gateway binds a fresh challenge to that connection, the owning device,
  session, one foreground window and its lifetime. No caller-supplied machine
  ID, transferable endpoint, replayed reply or second window can use it.
- The native endpoint accepts only one bounded literal paint and a clear.
  It exposes no readback to JavaScript, plugins, accessibility export,
  pasteboard, drag, printing, window restoration or general IPC. The platform
  must prevent presentation to a remote, shared, captured or mirrored display.
  A notification after capture is too late.
- The display must blank independently on loss of the secure session,
  channel or authority lifetime, including a stalled renderer or gateway.
  A timer in the application alone cannot guarantee this. If the platform
  cannot enforce these properties, stop at the synthetic experiment.

#### Proposed first read after platform qualification

1. A native user gesture selects one already shareable issue descriptor
   from a configured personal project. The gateway resolves the authenticated
   principal from its own current identity service and binds it to the verified
   native session. Never accept a principal asserted by the view. Refuse
   restricted discovery, missing descriptors, linked items and bulk reads.
2. Reuse the [project admission and access hold](../../../crates/nessa-gateway/src/product/provider_probe.rs)
   and [source and checkpoint checks](../../../crates/nessa-gateway/src/product/provider_board.rs)
   below the transport layer. Require the ordinary read grants **and** a
   distinct default-denied [Cedar action](../../../crates/nessa-issues/src/infrastructure/cedar/schema.cedarschema)
   for local display. Bind the decision to principal, organization, owner,
   project, registration, scope, source version, issue ID and item version,
   authority revision and verified surface lifetime. Neither an open reply
   nor a read capability grants access.
3. Through the existing supervisor require a fresh shareable open, exact
   visibility and one schema-valid, complete local-only issue reply within
   the existing frame bound. Accept no continuations. Keep raw frames,
   decoded text and every derivative
   restricted. Recheck authority before launch and each exchange. Revalidate
   visibility and hold current admission, source and surface through the
   final paint decision. Any mismatch or pending revocation cancels delivery.
   Bind the paint to a single use and a short, enforced expiry. Paint only
   the title as inert text. Never return content to a caller. No Product,
   web, relay or subscription path may initiate, redirect or observe this read.
4. Invalidate first on denial, uncertain visibility, expiry, provider loss,
   regrant, source change, lock, user switch, hiding or closing the window.
   Cancel pending reads, blank the surface and discard buffers. Recheck on
   every renewal, including upstream visibility. Reject delayed work from
   an earlier lifetime even after regrant. Never redisplay automatically.

No disk cache or persistent read receipt. Keep any required local read audit
to host-generated, content-free events in protected volatile memory. If policy
requires a durable record, refuse the read. Sync and write audit requirements
remain unchanged. Never put restricted bytes or derivatives into the
[backed-up issue database or outboxes](../../../crates/nessa-server/src/composition/backup/gateway.rs),
restore inputs, Sync Engine, relay, search, agent context, logs, crash reports,
telemetry, remote audit or exports. Memory-only operation by itself makes no
guarantee about OS snapshots, paging, dumps or third-party backups. Require
separate platform evidence before any release.

#### Release evidence

Use distinct synthetic markers. Assert the authorized owner's title inside
the native control and report only a boolean. Replacing admission with
unconditional denial must fail that positive test. Revoke while visible and
while a reply is held, then regrant. Assert clearing without refresh and no
late repaint. Repeat with disconnect, stalled peers, lock, capture and window
replacement. Deny same-UID substitutes, forwarded connections, browsers,
CLI, relay and paired devices. Verify a public control reaches each applicable
sink and the restricted operation never invokes it, including for derived
metadata. Exercise backup and restore separately. The existing
[process-only readiness test](../../../crates/nessa-gateway/tests/product/socket/subscriptions/provider_probe.rs)
does not exercise a native item read. Until this evidence exists, all
platforms stay closed.

### Saved provider mirrors

A shareable provider issue is saved as a Nessa mirror, like a GitHub mirror,
so a board lists from the issue store after one scope check instead of
reading every card from the provider. Content classified local-only is never
saved: each put carries its own classification, and a local-only put is
skipped without stopping the scope. A full scan, after a reselect or an
expired cursor, is staged and swapped in by one commit. This replaces the
first board's descriptor list and its rule that no issue text is cached; see
PROVIDER-024.

### Providers are MCP servers

The typed child protocol above becomes a fixed set of MCP tools, decided on
2026-12-17. A provider is an MCP server, started over stdio or hosted, that
lists the seven `provider_*` tools of the
[MCP provider contract](../../../protocol/providers/mcp/README.md). This is
not a generic MCP tool: the gateway validates every result against its own
copy of the schema, and the authority, change replay and residency rules of
this record hold as written there. Provider-specific views are MCP Apps
`ui://` slot pages, so adding a provider never forks the app. GitHub is the
built-in provider. The v1 pipe is deleted once GitHub runs on the contract;
see PROVIDER-025.

### Rollout

Keep existing host issue IDs, project links, pending-source fences, assignments
and audit history. Migrate each GitHub connection transactionally and version
its binding. Start a fresh provider scan if the old scan cannot be translated.
Reconcile by verified GitHub identity before exposing migrated rows. Move both
the board source and the desktop feed to the same process. Transfer sign-in
ownership via provider-local reauthentication when needed. No credentials in
migration exports. Cut over only after restart, migration and user-facing
regressions with synthetic upstream responses pass.

## Alternatives and consequences

An in-process plugin makes every credential available in the gateway address
space. A generic MCP tool leaves authority, change replay and residency
undefined, which is why the MCP contract fixes its tools and the gateway
checks them. A typed child protocol costs a supervised process and durable
adapter identity mapping, but enables adapters to ship independently.
Conformance must exercise both sides through the gateway before declaring an
adapter supported. This record proposes the boundary. It does not establish
that the host enforcers have shipped.
