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
classification. Every request and error is machine-local by default.
A failure may explicitly classify its code as shareable. Only a validated,
correlated shareable conflict can signal a version mismatch to Product.
Missing classification keeps the code private. The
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

### Synthetic polling history

Run `node scripts/providers/polling-fake.mjs` from the checkout. Send the
`open-scope` and `start-scan` requests from [vectors.json](vectors.json),
then send `changed` with the cursor returned by the preceding complete reply.
The fake accepts the same cursor after a fresh open in another process.
The second page renames an issue and reuses its original address. Polling
the terminal cursor returns an empty page. All successful replies are local-only.

For a fault on the second page, start the fake with one argument from
`truncate`, `rateLimited` or `revoked`. Restart without the argument to replay.
These are test harness controls outside the wire protocol. The fixture accepts
trusted synthetic input and exercises only open and changed. It cannot serve
live data or certify an adapter. Run the process tests with
`node --test scripts/provider-polling.test.mjs`.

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

To bind discovery to a project on that principal's own board, also set
`NESSA_ISSUE_PROVIDER_ID` to a non-secret registration name and
`NESSA_ISSUE_PROVIDER_PROJECT` to the project ID. Set both or neither.
Incomplete configuration disables the registration. With a binding the
request must match both configured identifiers exactly.

```json
{"type":"req","id":"probe-2","method":"providers.probe","params":{"binding":{"providerId":"qa-tracker","projectId":"default"}}}
```

The gateway also checks the `issue.setSource` grant, board ownership, project
access and absence of a stored source before launch and before delivering
success. Selecting any source explicitly, even Nessa, takes precedence over
this configuration. The check does not change the board source. Only the
gateway supplies the executable and opaque scope. The registration name and
project are never sent to the provider. A successful probe does not reserve
a project, authorize a sync or create a checkpoint.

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

## GitHub issue adapter

Build the Unix executable separately with
`cargo build -p nessa-server --features github-issue-provider --bin nessa-github-issue-provider`.
Run its HTTP checks and the handoff vectors with
`cargo test -p nessa-server --features github-issue-provider --lib -- composition::issues`.

This executable exercises the REST integration against a disposable loopback
fixture only. The adapter reads a private, single-link, owner-only
`github-fixture.json` in its working directory. Its fields are a positive
integer `repository`, a loopback `port` and a fresh `credential` consisting of
`synthetic-` followed by 32 random hex digits. Keep that file outside the
Nessa data directory and out of source control. Never use live credentials.
The provider host starts the executable in its own directory with an empty
environment. Register one executable per repository using the project binding
above, a stable `NESSA_ISSUE_PROVIDER_INSTANCE` UUID and the scope
`repository-<id>`. Select the registration with `issue.setSource`. Send
`issue.sync` with the returned source version as `providerSourceVersion`.
Repeat while paging. Request `issue.list` with that same version.

Only read and poll are offered. The adapter checks the repository ID and
public visibility on open and around reads. It uses GitHub's node ID for
lineage, counts pull requests in the page boundary and folds the server Date
and overlap into the cursor. If the repository ID and owner login match but
the repository name changes, the adapter scans from the start within its
usual bound. Failed or malformed pages leave the checkpoint unchanged. The host
applies returned changes atomically and infers no deletions from
absence. A changed owner login or repository ID invalidates the old cursor.
Transfer reconciliation, live deletions, multi-chunk reads and write-back
are outside this slice.
The adapter resolves an item by scanning the repository listing under the
existing scan budget. A truncated search or an oversized read is unavailable.
Use small fixtures within the host's exchange deadline and descriptor budget.
The board can fail closed when any requested item cannot be read.

**Credential transition.** Leave the existing GitHub sign-in, refresh vault
and native feeds untouched. A future live adapter must acquire its own
authorization independently, verify the account, repository and residency
before import, and prove parity on a disposable copy before any user chooses
to switch. Never give the adapter the legacy token or route provider
credentials through Product. A live source switch and rollback still require
separate implementation. No restricted native display has been verified.

### Why GitHub issue writes stay off

The opt-in adapter advertises only `read` and `poll`. A current item version
allows a read. The adapter cannot make an issue update conditional on that
version at GitHub.

- GitHub [limits conditional requests](https://docs.github.com/en/rest/using-the-rest-api/best-practices-for-using-the-rest-api#use-conditional-requests)
  on unsafe methods to documented exceptions. [Update an issue](https://docs.github.com/en/rest/issues/issues#update-an-issue)
  documents no such exception for `PATCH`. The [REST schema used by Nessa](https://github.com/github/rest-api-description/blob/b773c8cab42a20659b8aa3a5f26704a23e7bebb2/descriptions/api.github.com/api.github.com.2022-11-28.json)
  lists no expected version. An ETag can validate a conditional GET. A
  concurrent edit can still land between that GET and the PATCH.
- GraphQL [CloseIssueInput](https://docs.github.com/en/graphql/reference/input-objects#closeissueinput)
  and [UpdateIssueInput](https://docs.github.com/en/graphql/reference/input-objects#updateissueinput)
  have no expected issue version in the [public GraphQL schema](https://github.com/github/docs/blob/2304d40f5228d27e67254131817638a885e00c96/src/graphql/data/fpt/schema.docs.graphql).
  Neither API documents a durable receipt
  or deduplication guarantee for these edits. A GraphQL `clientMutationId`
  cannot prove an interrupted request was unapplied. Observing the desired
  state later cannot establish which actor set it.

Keep `writeBack` disabled until the upstream can perform the atomic comparison.
A durable uncertainty journal could prevent blind retries but cannot close
the race. Comment append has a separate contract without this comparison.
The adapter has no append journal or recovery implementation, so it also
declines comments. Existing native GitHub paths are unchanged.

The [fixture runner](../../scripts/provider-conformance.py) checks the
Product card and directly challenges fresh adapter processes with valid
v1 requests, including the current handle and version for a workflow close.
After an authorized open on a healthy fixture, each unsupported operation
must return a correlated `unsupported` failure. Only GETs may reach the mock.

### GitHub issue withdrawal fixture

A listing never proves deletion. An empty poll retains the mirror. A failed
request, malformed JSON or lost visibility cannot commit a page. The board
still checks visibility before serving a card. For an address change within
the registered repository, a put with the same GitHub node ID keeps the
mirror ID. A different node at the old number has independent lineage.
A conflicting address without evidence that the old occupant moved or was
deleted blocks the page.

The bounded fixture collects all changed HTTP pages in memory as one
provider page. It checks issue and pull request identities across pages.
After fetching each subsequent page it rereads the previous page. Any
difference rejects the entire batch before advancing the watermark.
A repeated number or node ID, incomplete HTTP response, or exhausted scan
or frame budget fails the batch. A retry starts at the committed watermark,
including for pending cursors from the previous adapter. This keeps moves,
swaps and address reuse in one transaction regardless of HTTP page order.
A mutable listing still provides no snapshot guarantee.

To simulate confirmed deletions, append normalized records such as
`{"repository":42,"node_id":"I_example"}` to the optional `deletedIssues`
array in the private fixture between runs. The fixture stands in for
verified GitHub `issues.deleted` deliveries. There is no webhook receiver.
Keep the ordered history for the lifetime of the registration. The adapter
checks the committed prefix on restart and rejects contradictions in the
rows it reads. Each withdrawal commits with the next valid page and its
checkpoint. A replacement on that page commits with the withdrawal. A
replacement on a later page commits separately. Keep fixtures small enough for
the existing private file and opaque cursor limits. History rollback or
overflow blocks syncing. A live adapter needs durable authenticated event
ingestion, bounded retention and recovery before relying on this evidence.

### Captured GitHub pull requests

For a disposable review run, add
`"review":{"issue":"opaque-1","number":8,"node_id":"pr-8"}` to the private
GitHub fixture. The association is explicit. This mode scans from the start
so a review can change independently of its issue. A PR stays off the task
list. A linked issue carries only the review handle. The adapter rechecks
the current pull at visibility and read time, including its repository,
node ID and version. The gateway still resolves and authorizes both ends.

The [mock HTTP response](../../crates/nessa-server/tests/composition/github-review.json)
bundles a REST pull response with two **fixture-only fields**. GitHub does
not return these fields on its pull endpoint.

- `fixtureRevisions` is an oldest-first archive of observed base and head
  pairs, REST file entries with patch text, and GraphQL review threads
  attributed to each captured head. A commit list alone cannot reconstruct
  this history. The last pair and file count must match the current pull.
- `fixtureVerdicts` is a complete, empty verdict connection. A partial or
  nonempty verdict set is unsupported. Checks and mergeability remain
  unavailable.

Only public, same-repository captures are supported. Each thread must have
one current single-line anchor with a known path, side and positive line.
Comments must refer to the captured head. The adapter trusts the captured
line location and patch text. It does not reconstruct hunks or verify line
membership. Repeated heads, repeated thread identities, outdated anchors,
missing patches, incomplete connections and fork reviews are unsupported.
The existing single-read and board limits still apply. No live archives,
GraphQL requests, automatic issue references, approvals, merge actions,
checkout, or review writes are enabled.

## Test a standalone polling fixture

Use Linux, Python 3.12 with `websockets==16.0` and `jsonschema==4.26.0`, and a matching Nessa
binary. From a clean checkout, build the host once with
`cargo build --locked -p nessa-server --bin nessa` or point the command
below at the directory containing a prebuilt host. The example requires
`/usr/bin/python3`. Keep Python assertions enabled.

```sh
python3 scripts/provider-conformance.py target/debug \
  --fixture crates/nessa-gateway/tests/providers/board.py \
  --scope synthetic-team-42 --check-write-denial
```

Replace the path and scope to exercise another implementation. Only run
trusted, self-contained **synthetic** fixtures in an isolated test account.
The executable runs as your user, including direct protocol checks outside
the supervisor. Never supply live credentials or production adapters.
The runner copies the file as private executable `adapter`, starts it
without arguments in its temporary directory and supplies `vectors.json`.
Use an absolute interpreter path for a script. Each invocation must read
the adjacent `scenario` file anew. This file is test input outside v1.

The runner initializes a disposable gateway, authenticates its local owner
and fills the seven `NESSA_ISSUE_PROVIDER_*` settings described above with
that identity, a fresh instance UUID, the copied program, the supplied
scope, provider ID `contract` and project `default`. It restarts the host,
selects the source, syncs and reads the board over Product. No host edits
or changes to an existing installation are required.

Implement shareable v1 `open` with exactly `read` and `poll`, plus
`changed`, `visible` and `read`. Use distinct opaque cursors and stable
handles. [board.py](../../crates/nessa-gateway/tests/providers/board.py)
is the reference for the following fixture sequence.

| Scenario | Fixture behavior |
| --- | --- |
| `contract-first` | Null cursor yields Original, more pages available |
| `contract-revoked`, `contract-limited` | Fail open with `revoked`, then `rateLimited` |
| `contract-partial` | Emit the next changed reply without the final `}` or newline, then exit |
| `contract-rollback`, `contract-resume` | Replay that complete page with one put adding Next, no more pages. The host injects a commit abort on the first retry |
| `contract-move` | Rename Original to Moved at another address and place Replacement at the old address |

Direct response checks reject duplicate keys and validate each frame against
the v1 schema before testing its meaning. The runner also sends `open` and `changed` directly with the saved cursor
for these three scenarios. Restoring the final brace must produce the same
JSON reply as both retries. Silence fails. The resumed board must commit
the same cursor, handle, address and version.

Omit `--check-write-denial` for polling alone. With it, immediately after
the first read, `close-ok` must also declare `writeBack` and expose the
same unchanged card at version `v1` with a close token. A mutation must create `dispatch` and change
`upstream` from `v1`. The runner uses the board's close token and expects
`forbidden`, a correlated denial audit and neither side effect. Capabilities
do not grant Cedar access.

A pass covers these scenarios only. By default fixture mode skips review
reads. It also skips the GitHub mock, permitted writes, conflicts, receipts,
comment submission, assignment, link creation, push and local-only delivery. Run the full suite below for the built-in
conditional write and GitHub cases.

### Add the read-only review profile

With the repository Rust toolchain available, add `--check-reviews` to the
fixture command. This runs a separate disposable registration before the
polling scenarios.

```sh
python3 scripts/provider-conformance.py target/debug \
  --fixture crates/nessa-gateway/tests/providers/board.py \
  --scope synthetic-team-42 --check-reviews
```

For `links-snapshots`, declare only `read` and `poll`. Return two issues
linked to one review in a complete first page. Follow the reference
fixture's patch and comment text. Both revisions consist entirely of
uploaded snapshots. The first contains two files named `one.txt` from
different uploads. The second revises only the first upload. The open
and resolved Markdown discussions stay on line 1 of the original change.

Each authenticated `issue.list` request with `providerReviewsFor` must
expose the same review snapshot only on the requested issue. Plain board
reads before and after must omit reviews. The runner also invokes the
gateway socket test `board_access_does_not_grant_provider_reviews`. This
separate host check uses the built-in fixture and a test-only Cedar forbid.
It requires a denied review request with no payload and unchanged issue
reads. It does not install a policy in the supplied fixture's gateway.

The profile checks projected Markdown source and existing links. Rendering,
review writes, verdicts, checkout and push are outside its scope.

### Exercise conditional close with the trusted fake

With Cargo available, run the polling and default denial checks followed
by the gateway's conditional-write tests.

```sh
python3 scripts/provider-conformance.py target/debug \
  --fixture crates/nessa-gateway/tests/providers/board.py \
  --check-conditional-write
```

This option accepts only the repository's board fixture and its default
scope. The supplied host must deny the close even when the fake declares
`writeBack`. The authorized cases use the same fake embedded in isolated
gateway socket tests with an explicit test-only Cedar permit. Those tests
authenticate and call `providers.closeIssue` with the displayed card token.

| Scenario | Required outcome |
| --- | --- |
| Current item | `applied` once. Sync reads back done with the original title, labels and workflow name |
| Upstream edits between read and mutation | `conflict`. Preserve the local checkpoint and audited intent. The next sync keeps the issue ID and shows the edited title and labels without applying the close |
| Provider applies then drops its reply | `unknown`. Reopen the registration. An uncertain receipt keeps the result unknown, then an applied receipt confirms the close. Sync reads back the change after exactly one dispatch |

The profile checks preservation of the attempted close as an audited
operation. Resolving a conflict still requires a new decision on the
refreshed card. No production policy changes, third-party write grants or
GitHub writes are involved.

### GitHub issue discussions

The synthetic GitHub adapter reads issue comments through the existing
repository client. For a positive count it requires increasing numeric IDs,
unique comment node IDs, an issue URL matching the fixture's numeric
repository and issue path, and a short final page within the client's ten-page
budget. A full tenth page cannot prove termination. A missing count, a count
mismatch, a changed issue listing around the fetch, or issue content too
large for one v1 chunk fails the operation. Absence of comments requires
an explicit zero count. GitHub does not provide an atomic snapshot across
these requests.

The issue version covers the ordered comment node IDs, author logins and
Markdown bodies. A stale version blocks delivery. The adapter relies on the
issue changes feed for rediscovery. A live service must still qualify edits
that do not advance the issue timestamp.

Product's provider card excludes issue bodies, comments and reactions.
Its ID cannot be used for `issue.read`. Keep using the legacy GitHub feed
for discussions and likes until Product has a bounded provider detail read
and the contract defines reaction semantics.

## Run the shared Product fixtures

On Linux with the same Python dependencies as above, `/usr/bin/python3` for the
fake, and the repository Rust toolchain, run from the checkout root.
Point the runner at the fresh build directory if your target path differs.

```sh
cargo build --locked -p nessa-server --features github-issue-provider --bin nessa --bin nessa-github-issue-provider
python3 scripts/provider-conformance.py target/debug
```

The [runner](../../scripts/provider-conformance.py) starts isolated local
gateways and a loopback GitHub HTTP fixture. It creates disposable identities,
databases and synthetic secrets. It takes no provider credentials. It checks
the declared capabilities and distinct revoked and rateLimited failure codes
at adapter open. Product deliberately reports both as unavailable.

| Check | Board fake | GitHub fixture |
| --- | --- | --- |
| Restart with a saved opaque cursor | Next provider page | Next scan with internal HTTP pagination |
| Interrupted input | Truncated changed frame | Malformed second HTTP page |
| Complete response with failed commit | Abort the receipt transaction | Same |
| Address reuse | Stable handle, new occupant | Stable node ID, new occupant |
| Repository rename | Outside this fixture | Full rescan across restart, rollback on truncation, stable card IDs |
| Issue comments | Outside this fixture | Ordered two-comment read and 101-comment pagination. Reject incomplete, rate-limited and stale reads. |
| Restricted read | Reject a local-only issue reply, then recover on a fresh shareable read | Reject a private repository and an outdated body version |
| Conditional workflow close | Separate write-capable fake configuration with test-only Cedar permit | Unsupported |

Both polling runs compare board IDs, stored addresses, cursors and receipts
across restarts and correlate committed syncs with the host journal. The runner
also invokes the existing gateway socket tests for concurrent edits, denial
and recovery by receipt after a dropped write reply. The commit fault is a
SQLite abort, not a machine crash. These fixture checks do not certify third-party
adapters, push, restricted display, comment writes, assignments, review mutations
or a live GitHub installation.
