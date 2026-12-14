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
Store local-only material in a separate machine-private, backup-excluded
store. Disable persistence if the host cannot enforce that exclusion. An
authenticated OS-local channel and device binding admit local rendering.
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
undefined. A typed child protocol costs a supervised process and durable
adapter identity mapping, but enables adapters to ship independently.
Conformance must exercise both sides through the gateway before declaring an
adapter supported. This record proposes the boundary. It does not establish
that the host enforcers have shipped.
