# Issue and review providers, version 1 (proposed)

The [schema](v1.json) describes UTF-8 JSON messages, one per LF-terminated
line on a dedicated stdio pipe. Resolve the referenced IssueStatus from
[product/v1.json](../product/v1.json). A frame has a 1 MiB limit including LF.
Reject a longer line while reading. Reject malformed UTF-8, duplicate object
members, unknown fields, versions or frame variants, and terminate the channel.
A host picks the executable from local configuration. No frame can start a
process, choose a URL to fetch or supply a shell fragment.

**Session.** Each process session belongs to one host principal, connection,
authority epoch and requested scope. Send open first. A successful open
attests the adapter can currently access that scope. Read requires the read
capability and a successful open for the same principal and scope. Revalidate
the scope with a fresh open and each referenced item with visible(handle,
version) before a read or delivery, including both endpoints of cached links,
and before a write. Visible verifies current upstream access and classification
for that exact version. A missing or inaccessible item returns revoked and a
superseded version returns conflict. Suppress its projection until a new sync.
Every visibility response can tighten the classification. On an unavailable provider, fail closed. Serialize calls and
match id and operation on success, id on failure. Reject stale or unsolicited
replies. Hints can arrive between frames. A revoked hint fences the entire
session immediately, including outstanding responses. A change hint schedules
changed from the last committed cursor. An updated capability hint requires
a new handshake. A poll-capable provider supports periodic wakeups. Push-only
providers must signal catch-up on opening a session and after reconnect.

**Data.** Treat every successful reply as one classified value, including
its addresses, cursor and capabilities. Mixed pages take the most restrictive
classification. Every request and error is machine-local by default. The
host also applies its own more restrictive residency and Cedar decisions as
described in [ADR 2269](../../docs/adr/todo/2269-issue-and-review-providers.md).
An authenticated host channel supplies the destination machine identity.
A provider cannot name that identity or authorize a transfer.

**Identity.** The host maps (connection, handle) to a host-minted ID. A
handle represents one lineage, including moves, for that connection's
lifetime. The adapter must persist surrogate handles when native IDs can
change or be reused. If continuity cannot be established, publish removal
and a fresh handle. A put replaces the previous visible address. Address
reuse cannot resurrect an old host link. A removal withdraws visibility in
the session's scope only. A move between scopes emits removal for the old
scope and put under the same handle in the new scope. A host that lacks
access to the destination sees only removal. A late removal from the old
scope must not delete the new binding. Host-owned links identify both ends
by host ID. A provider write of linkChange uses handles within one connection.
Reading an issue returns its full reviewHandles set and its current comments with
connection-local identities scoped to the parent. Resolve each review handle
through the host binding, requiring access to both endpoints before display.
Conversation and local-change links stay host-owned.

**Sync.** Null starts a consistent full scan of one scope. Non-null resumes
the exact opaque token. The provider returns ordered changes and a durable
next cursor, even on an empty page. Each put carries a bounded descriptor
(handle, address, version and content kind). Commit the descriptor and hide
superseded hydrated views before requesting the content. A later change in
the same scope can be committed while any object's content is still loading. More means fetch again immediately.
A response with more=true must advance. More=false completes the scan;
future polls resume from its cursor. Serialize per-scope sync. Commit all
records, host identity bindings, audit and cursor atomically, conditional
on the input cursor and current authority epoch. A partial page, a crash
before commit or a failed validation leaves the previous checkpoint intact.
The adapter must be able to replay a response without gaps from that cursor.
On cursorExpired stage a new full scan under a fresh generation and hide
stale visibility pending reconciliation. Only its final commit retires
missing bindings. Revocation invalidates staging and outstanding reads.
Rate limiting retains the checkpoint and enters bounded exponential backoff.

**Content reads.** Read takes a handle, immutable version and opaque
continuation (null starts). Each reply carries up to 64 KiB of bytes in
lowercase hexadecimal (two characters per byte). Concatenate decoded bytes before decoding UTF-8. Null next
marks the final chunk. Otherwise next must advance. Bind each continuation
to the caller, scope, handle and version. Retrying the same token yields the
same bytes or a typed failure. A superseded version returns conflict. On
an expired continuation restart that item's read. Changed cursors are
independent of content reads.

Stage bytes in a quota-limited origin-private store. Enforce byte, time and
chunk-count budgets before allocation. Budget exhaustion marks only this
item unavailable and leaves the scope checkpoint intact. Join classifications
of descriptor and every chunk. Check current authority and version on each
chunk and before publication, validate complete JSON against
`$defs/content` and its descriptor kind, and discard stale or malformed
assemblies. Discard staging on restart and safely restart the read from null.
The host never exposes a partial revision.

**Workflow and mutations.** Nessa's board uses the fixed state referenced
by the schema. Native workflow name and labels accompany it on reads and
writes. Preserve unrelated native fields on a write. On a mapping the adapter
cannot round-trip, return unsupported before acting. Comment, thread and reply
require comment, workflow requires writeBack, assign requires assign,
linkChange requires linkChange, and verdict requires verdict. Read alone
is read-only. Append carries an operation ID. Appending a comment changes no existing
comment and needs no object-wide compare-and-set. An anchored thread append
requires its immutable revision and file to exist. Mutate carries an operation
ID and an expected opaque object version. Persist each intent before dispatch.
For mutate, atomically compare the version before applying the requested change. Conflicts retain both versions for
explicit resolution. Reusing an operation ID binds the original payload and
outcome. After an interrupted call query receipt first. Only an authoritative
unapplied result permits retry of the same operation. An adapter without
upstream deduplication must journal uncertainty before dispatch and answer
uncertain across restart when it cannot establish the outcome. Disable mutation capabilities that require conditional updates if the adapter
cannot honor them. Preserve the GitHub board's read-only grant on migration.
Treat every provider write as egress to its upstream. Check the complete
provenance of the payload and target metadata before dispatch, including
comments and issue-to-review links. Deny local-only dependent writes even
when both adapters run on the originating machine.

**Review.** The revisions array is in publication order, oldest first.
Revision and file handles are scoped to the review and revision respectively.
Replies address a thread by its thread handle within the review. A host rejects duplicate members by identity and dangling anchors or verdicts.
Old anchors stay on their original revision. Each file carries either a
provider patch with an explicit repository or uploaded-snapshot origin, or a declared local repository
binding and immutable base/head revisions. Resolve checkout only against a
locally registered repository and verified immutable object IDs. Read objects
through the host's git adapter without external helpers, hooks or checkout of
provider paths. Display paths as data. Multiple files can name different
repositories. A verdict applies to exactly the specified revision.

**Errors.** Revoked closes access. Conflict requires a fresh version.
Unavailable and rateLimited are retriable reads. CursorExpired requires
reconciliation. Unsupported removes the indicated affordance pending discovery.
Uncertain blocks automatic redispatch. No free-text diagnostics cross the
wire. Issue and review content represents the full value at one immutable version.

The [wire fixtures](vectors.json) exercise decoding. Behavioral conformance
also requires the scenarios in the [feature plan](../../design/features/issues/providers.md).

### Review status

The required status describes the review at the version returned by changed.
Lifecycle, checks and mergeability are independent observations. Any change to
them, including loss of information, requires a new opaque version and a put
for the same handle, even if the latest revision and its verdicts are identical.
Read returns that version's complete review. Replace the previous status as a
unit. Reject a late read against a superseded version. Apply the same visibility,
classification, Cedar and delivery checks to status, check names and URLs as to
the rest of the review. URLs are untrusted display data.

Use unavailable independently for each unknown or inapplicable fact. For checks,
send either an aggregate observation or the complete nonempty list of current
runs. With a list, any failure wins, then pending, then unavailable, then pass.
If the list is partial, supply an authoritative aggregate or unavailable.
Conflicting indicates an observed merge conflict. Blocked means a known
obstacle other than a conflict. Mergeable describes the provider's assessment
of the current revision. It grants no permission. Never infer a passing check
from an empty list, approval from a merge, or readiness from absence of a
conflict. A positive readiness indication requires an open review, passing
checks, known mergeability of mergeable and current approval under host rules.
An uploaded snapshot can have unavailable mergeability throughout its lifetime.

### Gateway probe

On Unix, configure one trusted executable in the environment used to start the local
gateway. Set `NESSA_ISSUE_PROVIDER_PROGRAM` to its absolute path,
`NESSA_ISSUE_PROVIDER_SCOPE` to the opaque scope and
`NESSA_ISSUE_PROVIDER_ORGANIZATION` and `NESSA_ISSUE_PROVIDER_PRINCIPAL` to
the Nessa identity that owns this registration. These are non-secret selectors.
The provider resolves its own identity and credentials. Restart to change
the registration. Other platforms decline registration until supervised
process-tree cleanup is available.

With a current administrator session authorized by Cedar for
`credential.manage`, send this Product request on `/session`.

```json
{"type":"req","id":"probe-1","method":"providers.probe","params":{}}
```

The gateway sends one v1 open frame on a new private pipe, closes its input
and reads up to one frame through EOF within three seconds. The child runs
in the executable's directory with its environment cleared. Only one probe
can be active per registration. The process must finish its reply on EOF.
The host validates the correlation ID, frame, classification and capabilities
and awaits process cleanup. A shareable reply with read support can yield
`{"readable":true}` after a fresh authorization check. A local-only response,
failed handshake, unsolicited hint or missing registration yields the same
`temporarily_unavailable` error. A provider cannot supply a Product error.
The result grants no access to items.

The local `provider-probe-audit` directory holds host-generated start and
handshake outcome records linked by operation ID. A started operation without
an outcome indicates an interrupted or uncertain attempt. The outcome
separates the exchange from cleanup and from authorization to deliver it.
Disconnecting the waiter leaves the attempt running through cleanup and audit.
If cleanup is uncertain the registration retains the handle. The next
authorized probe only retries release and records the original operation ID.
A failed audit write blocks new launches and positive answers. It still
allows necessary cleanup. Only confirmed release permits a subsequent launch. This protection lasts
for the lifetime of the registration. Restart does not prove prior cleanup.
This slice exercises discovery only. Sync and item reads require their own
admission, storage and delivery boundaries.
