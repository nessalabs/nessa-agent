# Issue and review providers

## User intent

A team can configure its own tracker and review service and use the same board,
review, permission and audit surfaces as GitHub. Its provider authenticates on
the machine where it runs. Material classified local-only stays on that machine.

## Requirements

- **PROVIDER-001**: A supervised adapter opens without handing credentials to the gateway. Its declared operations limit what people and agents can request. Cedar authorizes the principal, action and resource at execution and at delivery.
  Required scenarios: read-only, policy-denial, provider-restart
- **PROVIDER-002**: A host identity survives explicit moves across scopes. Address reuse creates a distinct object. A changed-since page and checkpoint commit together. Concurrent writers use expected versions and durable mutation receipts.
  Required scenarios: opaque-page, moved-and-reused, crash-mid-page, duplicate-delivery, concurrent-edits, throttled
- **PROVIDER-003**: Local-only inputs and derivatives reach only authenticated same-machine consumers. Loss of authority hides projections and invalidates queued deliveries, searches, aliases, links and receipts. Audit captures outcomes without provider text.
  Required scenarios: export, remote-device, derived-link, revoke-during-sync, revoked-restart
- **PROVIDER-004**: Issues preserve provider workflow fields and link to reviews, conversations and local changes. Reviewers can inspect ordered revisions across repos or uploaded snapshots, discuss anchored lines and submit verdicts.
  Required scenarios: custom-state-round-trip, multi-issue-review, outdated-thread, snapshot-diff
- **PROVIDER-005**: Existing GitHub connections, board items and links survive a retryable migration. An adapter qualifies by passing the shared suite.
  Required scenarios: github-migration-restart, github-board, fake-provider

- **PROVIDER-006**: A status-only change creates a fresh review version while retaining revisions and verdicts. Unknown lifecycle, checks and mergeability stay unavailable.
  Required scenarios: same-revision-status, unavailable-status

- **PROVIDER-007**: Only the configured administrator can probe the fixed local provider. A read-capable shareable handshake permits a positive answer. Missing or malformed capabilities, unclassified or local-only data, failure and revocation yield no provider details.
  Required scenarios: admin-probe, denied-before-launch, restricted-reply, revoked-before-delivery

## Plan

1. Propose the process contract and check synthetic wire fixtures.
2. Integrate host confinement, durable sync, policy and GitHub migration.
3. Extend review and run conformance and user-facing regression checks.

## Adversarial review

A fresh reviewer traced the board source store and the separate desktop feed.
The proposed protocol now revalidates individual versions before delivery,
fences interrupted scans and treats an unconfirmed write as uncertain.
Regression scenarios must include a queued delivery during reclassification,
a lost acknowledgement followed by another edit, and an expired cursor during
a full reconciliation. The review identified these as host integration tests.

## Sync fixture

- **PROVIDER-008**: A synthetic polling source replays a fixed history over the v1 pipe. A new process can resume the same scope with the opaque cursor from a complete page. A truncated reply provides no checkpoint. The history changes one address and then reuses the old address for a new lineage.
  Required scenarios: restart-replay, interrupted-replay, poll-failures

| Input after open | Fixture response |
| --- | --- |
| Null cursor | First page with an opaque continuation |
| Continuation in a new process | Rename and reuse, then a terminal cursor |
| Terminal cursor | Empty completed poll |
| Unknown cursor | Expired cursor |
| Interrupted, throttled or revoked continuation | Partial line or typed failure. Normal replay accepts the previous cursor. |

These checks establish adapter inputs for the host tests. The host must separately prove atomic publication, authority fencing, and residency.

## Probe ordering

| Observation | Registration and audit | Product |
| --- | --- | --- |
| Busy or wrong identity | Leave ownership unchanged | Unavailable |
| Start record fails | Block new launches. A retained control still gets an authorized cleanup attempt | Audit error |
| Admission lost before launch | Record no launch | Deny |
| Start fails | Record start failure | Unavailable |
| Child starts | Registration holds its control before any wait. The attempt continues if the waiter disconnects. | Wait |
| Exchange finishes or times out | Record the exchange and cleanup separately. Only confirmed release clears the control. | Require shareable read and confirmed cleanup |
| Release remains uncertain | Keep control. The next admitted probe retries cleanup only and journals the original operation ID. | Unavailable even if retry confirms release |
| Outcome record fails | Keep any unresolved control | Audit error |
| Delivery | Recheck registration and Cedar | Return only the host projection |
| Started record without an outcome | An interrupted or uncertain attempt | Unavailable |
| Restart of the gateway | Proves no earlier cleanup. The protection lasts for the registration's lifetime | Unavailable until a confirmed release |

## Restricted probe delivery

- **PROVIDER-010**: Only a shareable handshake can produce a positive Product reply. Restricted capability metadata never enters a subscription or the audit phase.
  Required scenarios: process-only, board-isolation

| Receiver | Valid local-only open with read | Missing classification or revoked grant |
| --- | --- | --- |
| Direct, forwarded, paired or relayed Product connection | Unavailable | No success |
| Board subscription and issue page | No change | No change |
| Same-process test consumer after current probe admission | Consume one synthetic readiness bit | Deny |

The consumer is a test control with no socket, event queue or disk cache. Its
permission covers only the configured administrator's probe. It grants no item
access. Product has no verified local display endpoint. Reject restricted
metadata before constructing audit evidence or queuing a reply, even for a
desktop session on loopback. A future renderer needs its own non-forwardable
destination and fresh item authorization. [ADR 2269](../../../docs/adr/todo/2269-issue-and-review-providers.md#local-only-display-stays-disabled) defines the prerequisite native experiment and its positive and negative controls.

## Project binding preflight

- **PROVIDER-011**: A configured project binding selects exactly one registration and provider scope for the named personal board. The caller can name the binding but cannot set it, change scope or replace a stored source.
  Required scenarios: binding-owner, binding-denied, binding-recheck

| Input or transition | Launch and delivery |
| --- | --- |
| No binding configuration and empty request | Existing discovery only |
| Incomplete or invalid binding configuration | Registration unavailable |
| Missing or different selectors on a bound registration | Deny without launch |
| Matching project and provider, current probe and source grants, permitted board and project, no stored source | Open the configured scope after the durable intent. Repeat admission before returning readiness |
| Grant lost, project no longer reachable or stored source appears after intent | Skip launch if detected before starting, suppress positive result if detected after launch |
| Authority revision changes across either grant or the project checks | Discard the decision |
| Unconfirmed cleanup and a source is selected | A current registered administrator may retry cleanup only. Do not start or deliver a positive result |
| Local-only or unclassified response | No positive Product result even for the same owner |

The binding lives only for the registration lifetime. It does not write a
source row, reserve a project, authorize a sync or import any item. The source
store remains authoritative. A later sync must recheck admission and fence
the source version in its own transaction. The same-device display control
is the test-only in-process consumer in PROVIDER-010. A reject-all implementation
would fail that positive control. No Product socket proves a local display.

## Select a provider source

- **PROVIDER-012**: An owner can select the configured registration on a personal project after a shareable read handshake. The selection is visible with sync off. It grants no item access.
  Required scenarios: source-selection, restricted-selection, stale-selection

Use `issue.setSource` with `projectId`, the current `sourceVersion` and
`source: {kind: "provider", providerId}`. The project and public identifier
must match the registration. Its opaque scope stays in the gateway. Ordinary
`providers.probe` still checks an empty project. Selection also accepts a
versioned Nessa or provider source. Switch an existing GitHub source back to
Nessa explicitly first. Leaving a provider requires a versioned release to
Nessa under registry and owner guards before choosing GitHub. Channel creation accepts no provider selection.

| Event | Result |
| --- | --- |
| Wrong project, provider, owner or supplied scope | Refuse before launch |
| Project pending, version stale or either Cedar action unavailable | No selection |
| Missing classification, local-only response, child failure or lost authority during open | No selection |
| Readable shareable result and confirmed cleanup | Recheck both actions and project, compare source version at commit |
| Same registration selected again | Keep version |
| Restart without a stable instance | Keep the choice with sync off. Reselection checks a fresh registration and increments the version |
| Change away from a provider | Require the current version |

After a readable handshake, the gateway holds registry admission before
taking the owner movement guard. The launch snapshot, held snapshot and
final Cedar check must agree, even across a revoke followed by a regrant.
The commit task owns both guards through the source write if the socket
stops waiting. No registry hold spans the child process.

The v4 to v5 step appends a nullable registration UUID to project_sources.
A non-null registration distinguishes a provider on the existing non-GitHub
row. It is valid only when armed and without repository fields. Older rows
retain their source, scan and links. The UUID identifies one lifetime of
the configured binding. Backup can copy the host UUID. No provider scope,
program, reply or credential belongs in this field. A restored UUID cannot
authorize a read.

## Read a small provider board

- **PROVIDER-013**: The configured personal owner can explicitly poll one shareable page and list provider cards while the pinned registration, project authority and upstream visibility still hold.
  Required scenarios: atomic-resume, board-delivery

An operator opts in with a non-nil UUID in `NESSA_ISSUE_PROVIDER_INSTANCE`.
Keep it stable across restarts of one trusted installation. Rotate it before
replacing an adapter or switching its account. The registration incorporates
the UUID, executable path, organization, principal, project, provider and scope.
It does not attest executable bytes or the account behind provider-held auth.

Pass `projectId` and `providerSourceVersion` to `issue.sync` or
`issue.list`. The latter returns an additional `providerBoard` with
`sourceVersion`, `more` and read-only cards. Call sync again for each
paging outcome. Each committed page wakes the project feed. The feed
compares checkpoint revisions so `issue.sourceChanged` fires even when the
outcome repeats. Several commits can produce one event for the latest
revision. No descriptor, cursor or revision enters the event. Mounted
boards reload through a fresh authorized list request.
The operator needs the existing probe and selection permissions as well as
the requested action and project access. The socket writer rechecks admission
and the saved checkpoint and holds the registry, owner and project guards
through send. A child has three seconds to complete its exchange.

Version 6 stores the shareable cursor, descriptors, host IDs and revision
together. The issue backup includes those fields and operation receipts.
The host journal records sync intent and committed or unconfirmed outcome
under the same operation as the child phases. Only a receipt
for the matching operation proves commit. [PROVIDER-024](#save-provider-issues-as-mirrors)
replaces the descriptor list and the per-card reads below with saved mirrors.
The first implementation handles one scope, at most 32 distinct handles
including tombstones, a 1 MiB checkpoint and single-chunk issues and reviews up to
1 MiB combined decoded content. Every active issue must pass visibility
before read and again before returning cards. Each frame also requires
current project admission, the original registry epoch and checkpoint. Restricted, failed or partial
exchanges produce no cards or page write. There is no automatic retry,
cursor-expiry reconciliation, cross-scope move, push or write-back here.

The provider slot belongs to the operation. A child finishing does not
release a pending board's slot. This orders provider observations with
commit and delivery even if a classification changes at the same version.

| Event | Registration slot |
| --- | --- |
| Overlapping probe, sync or close | Refuse without launching |
| Overlapping board or review read | Wait up to three seconds for the slot, then recheck admission before launch. On timeout refuse without launching |
| Child failed or returned restricted content | Suppress result, retain cleanup ownership if uncertain |
| Complete shareable page | Hold through the source transaction |
| Complete shareable board | Transfer to the socket writer through send or abandonment |
| Source released or Cedar access lost | Keep rechecking independently of slot ownership |

## Select and read from desktop

- **PROVIDER-014**: A personal project offers a configured durable provider through the existing Tasks picker. The owner can sync one page and see read-only cards in the existing task list and board.
  Required scenarios: picker-admission, source-order, provider-board

Only a direct, authorized `issue.readSource` can offer the public provider
identifier. This is a configuration hint. It launches no child, contains
no provider credential or scope and grants nothing. The gateway still
checks the current binding and Cedar at selection, polling and delivery.
The picker only offers Nessa as the transition out of a provider. Select
Nessa before switching between GitHub and a provider. The runner remains
off. The owner requests each page explicitly.

| Event | Desktop result |
| --- | --- |
| Initial source frame or later provider change | Re-read the option for this feed and discard earlier replies |
| First selection | Offer Sync tasks in the personal Tasks view |
| Page committed | Display verified titles, normalized status, native state and labels. Offer the next page when available |
| Refresh with a saved outcome | Read the checkpoint again through the authorized list request |
| Another sync, different source or lost feed | Drop the displayed provider snapshot and close its detail |
| Restricted or unavailable reply | No provider cards. A new attempt requires another authorized request |

The cards live in the mounted view. Only the public option enters the
project source model. Opening a card shows a read-only detail. Desktop
offers no provider mutations. Existing local tasks keep their
own detail and the shared-project view never requests provider content.

Durable selection requires both read and poll from the live handshake.
A read-only probe alone can still succeed on a push-only adapter.
A mounted provider view checks the latest source version and sync outcome
before reading a saved page, including after switching back from Chats
while another component kept the project feed alive. Empty and partial
pages with more results suppress totals and offer Load next page.

## Inspect linked review metadata

- **PROVIDER-015**: An owner can check linked reviews from a read-only provider task. Two issues may resolve to one review.
  Required scenarios: linked-reviews

Use Check linked reviews on any such task. The action itself reveals
nothing about links. Desktop requests `issue.list` with `providerReviewsFor`
set to the host issue ID on the configured project and source version.
Only the selected card can include summaries. The existing pull request
row shows title, lifecycle and revision count. The row makes no readiness inference and supplies no provider navigation target. Dismissal drops summaries.
Refreshing always requests new authorization. An open review follows the checks below.

| Input | Outcome |
| --- | --- |
| Earlier issue-only checkpoint | Treat its descriptors as issues |
| Review put | Bind its handle and version within this same scope and registration |
| Kind change on an existing handle | Refuse the whole page even after removal |
| Current owner requests links | Require board admission, list and changes read grants, and a separate readProviderReviews Cedar decision on this owner, project, registration and version |
| No links, unknown target, revoked access, restricted frame or stale version | Return no projection and clear the displayed snapshot |
| Valid issue and reviews | Verify visibility of each at read and again at delivery under the board guards |

Absent and inaccessible links give the same message. Reload tasks reads the current board again without polling.

Reviews share the board limits. Resolve only from the current checkpoint.
Never consult GitHub or change native manual references for this operation.

## Read a provider revision

- **PROVIDER-016**: A reader can inspect an ordered revision, supplied patch and its existing anchored comments while authority remains current.
  Required scenarios: revision-order, anchored-discussions, visible-revocation

The gateway validates the complete review as one classified value before
delivery. A snapshot ID identifies the host review at the current board
checkpoint within this issue and binding. The desktop never requests a
path, command, remote URL or revision from a displayed string. It offers
a review selector when several reviews exist. The repository Changes viewer
opens at the latest revision and lists its files and discussions together.
The task title heads the dialog. Metadata shares a row with the read-only
indicator and review action. The desktop coherence screen
`issue-provider-reviews` checks both same-path files and a revision change.
An anchor must name an existing revision and a file within it. A path
or a file handle reused by a later revision carries no discussion across.
The viewer qualifies paths when origins differ or names repeat or collide with a directory. It numbers origins in first-seen order across a review. Snapshot, repository and checkout identities have distinct namespaces. It omits the original handles. Discussions use Nessa Markdown with inert link labels, image descriptions and code fences. The repository DiffFile renders a single unified hunk starting at line one.
The adapter admits the display path and patch together because the viewer
embeds the name in a patch header. A missing basename, control character or
line separator keeps the path out of the parser. In that case, show the
original patch in Nessa CodeBlock, just as for gaps,
unsupported headers, invalid counts or changed lines repeated on the opposite
side. Limit synchronous diff computation to 500 patch rows. Larger inputs use
the same literal fallback. No omitted context is synthesized.
Review marks are transient per snapshot, revision and file, never posted.
The provider-patch tests check both paths. A checkout reference has no patch here.
Line numbers identify the original side and position, without inferring
whether the provider included the line in its patch.

The small board supports up to 32 revisions and 128 files per review,
with 128 KiB of serialized review projections combined for a task.
The existing exchange and frame limits still apply. Reject the request
as a unit on overflow. Do not truncate a hunk or detach a comment.

| Event while a review is visible | Result |
| --- | --- |
| Feed ends, project changes or the source is replaced | The current feed and source no longer qualify the review for display |
| Document becomes hidden | Withdraw the review and stop checking |
| Five seconds since display or the last successful check | Ask for the same guarded issue list including this review set, without syncing |
| Same board and snapshot IDs | Keep the selected revision and file visible |
| Failure, changed projection, or no answer by ten seconds from the last successful check | Withdraw the snapshot and offer a fresh board read |
| Dismissal or another request | Ignore any prior pending answer |

These are foreground timer targets. A suspended event loop may run callbacks
late. The provider does not hold an open push session. There is no new
background sync, local checkout, write action or restricted delivery.

## GitHub adapter parity fixture

- **PROVIDER-009**: With synthetic GitHub input, v1 changed and read replies keep issue lineage across a renamed address, preserve the native state and labels, and resume a scan after adapter restart without exposing a numeric offset to the host.
  Required scenarios: github-address, github-state, github-resume, github-shift

| Input | V1 fixture expectation |
| --- | --- |
| Same repository ID and owner, new repository name | Restart the bounded scan without a watermark. Keep node identities and refresh addresses even outside the overlap. |
| Owner or repository ID changes | Refuse the old cursor. Never infer transfer from a matching name or issue number. |
| Full scan after repository rename or renumber with the same issue node ID | Stable handle and scope, fresh address and version |
| Different node at a reused address | Different handle |
| Open, completed or not planned | Todo, done or canceled. Keep the original state, reason, project status and label names. |
| Pull request at the page boundary | Count it for pagination and skip it in issue output |
| Lost reply and fresh adapter | Same input cursor and unchanged fixture produce the same descriptors |
| Previous page boundary moved | Rescan from the original lower bound |
| Completed scan | Resume with GitHub server time minus the existing overlap |
| Cursor for another repository, invalid input or stale read | Reject without issuing a new checkpoint or returning stale content |

This is a read-only synthetic contract exercise. It does not project items into
the board, reconcile removals, authorize real reads or persist provider data.
The existing mirror still skips first-seen closed issues and keeps local edits.
The fixture's native project status is supplemental test input. A real adapter
must obtain it separately if available. No connection or credentials enter
the fixture.

## Disposable GitHub handoff

- **PROVIDER-017**: A synthetic, explicitly paired GitHub mirror can retain its ID at a provider checkpoint. Manual references have no ownership.
  Required scenarios: github-handoff, github-transfer

| Input | Expected result |
| --- | --- |
| Opt in at a known complete legacy checkpoint with an explicit node binding | Switch source and save the first descriptor together, or keep the original source on failure |
| Reopen and replay the same page | The store rejects the repeated nonempty cursor. Both issues, checkpoint and receipt count stay unchanged |
| Closed upstream at a new version | Only the paired mirror closes. The manually linked native task stays intact |
| Repository name change with same identity | Reconcile from a fresh scan in the same scope |
| Different repository ID | Refuse the old binding even for the same number and node |

This storage witness uses a disposable database and synthetic shareable pages.
It makes no change to the live source picker, credential handling, comments,
reactions, or multi-repository feed.

## Conditional provider close

- **PROVIDER-018**: Only an explicit Cedar permit and current writeBack capability can close a shareable provider issue. The default policy grants no closes.
  Required scenarios: close-version, close-denied, close-receipt

| Input | Expected result |
| --- | --- |
| Current card token and matching upstream version | Preserve labels and native workflow name. Apply done once and audit the outcome |
| Concurrent provider edit | Report conflict and retain the local checkpoint and audited close intent. On sync, show the competing title and labels under the same issue ID |
| Missing grant, stale registration, restricted content or missing capability | Send no mutation |
| Lost reply or repeated close | Consult the receipt for the durable operation. Report unknown if uncertain. Never redispatch |

A close token identifies one intent per registered handle and item version.
The private audit directory retains the intent for the registration lifetime.
An operator must reconcile unknown outcomes upstream and sync the board.

## GitHub HTTP provider

- **PROVIDER-019**: The opt-in GitHub executable imports public synthetic issues over the supervised v1 pipe. Only the adapter authenticates HTTP requests.
  Required scenarios: github-http-board, github-http-denied

| Input | Expected result |
| --- | --- |
| Authenticated owner selects the provider and syncs a page ending with a pull request | Only issues reach the board. Preserve native labels and state. |
| Fresh processes resume from the opaque cursor | Restart at the committed watermark. Reuse the original card identity. |
| Same-owner rename during a restart | The GitHub profile in `scripts/provider-conformance.py` rejects a truncated second page, then commits the returned addresses together with unchanged card IDs. |
| Upstream rejects credentials, changes repository identity or withdraws public visibility | No further page committed or card delivered |
| Synthetic credential reflected in a response | No credential in provider frames, Product responses or host audit |
| Markdown body and discussion counts | Read the versioned body on the provider wire. Return only board fields to Product. Reject stale reads after a body-only edit and resume when the original version returns. Return current ordered comments on the wire. A comment-only edit invalidates the old version. A partial or rate-limited discussion fails the whole read. |
| GitHub issue with a current version | Advertise only read and poll. Omit the Product close token. A direct workflow edit, comment append or receipt request returns unsupported without an HTTP write. |

This slice uses a disposable HTTP service. Existing GitHub sign-in, refresh,
mirrors, manual links, comments, reactions and multi-repository feeds stay on
their existing paths. Native restricted display remains unverified and denied.

- **PROVIDER-020**: Reconcile synthetic GitHub issue moves by node ID and withdraw a mirror only on explicit, repository-bound deletion evidence.
  Required scenarios: github-lineage, github-withdrawal

| Input | Expected result |
| --- | --- |
| New address with the same node ID, old address reused by a different node | Keep the moved card ID and mint a separate ID at the old address |
| Missing listing row, partial HTTP reply or lost visibility | Never infer removal. Reject failed pages without advancing the checkpoint. |
| Move, replacement or swap spans HTTP pages in either order | Commit one validated change set. No intermediate address collision or partial receipt. |
| The preceding HTTP page shifts while fetching the next page | Discard the entire batch. Retry from the last committed watermark. |
| Another node takes the previous page’s final number during restart | Replay pending scans from the prior watermark. Import the issue that shifted onto the previous page. |
| Explicit deleted issue event in the fixture, retry and restart | Commit withdrawal with the cursor. Keep unrelated cards and reject event history rollback. |

- **PROVIDER-021**: An explicitly linked GitHub fixture pull request opens through the existing read-only review surface.
  Required scenarios: github-review, github-review-denied

| Input | Expected result |
| --- | --- |
| Configured same-repository PR and issue, ordered captures and anchored Markdown | Display the current lifecycle and the captured files and threads under their own revisions. Keep PRs off the issue board. |
| Same head with changed lifecycle, patch or discussion | Reject reads of the old version. Refresh review metadata on the next successful sync even if the issue is unchanged. |
| Wrong repository, wrong node, missing patch, unknown anchor path, incomplete connection or latest capture mismatching the pull | No page or review released |
| Structured native workflow value | Keep it for round-trip. Show and search human-readable state and labels without serialized objects. |
| No review fixture configured | Preserve the existing issues-only path |

The [issue-provider-structured browser check](../../../verification/eval/desktop/coherence-helpers/coherence-screens.mjs)
requires zero matching rows for a serialized field name, one for the
displayed status and label, and just the status and label in the dialog.
Run it with `pnpm eval:coherence --screens issue-provider-structured --engine chromium,webkit --shots <dir>`.

- **PROVIDER-022**: Opening a linked review uses the desktop repository Changes viewer. The task dialog yields to one focus surface.
  Required scenarios: shared-changes

| Input | Expected |
| --- | --- |
| A linked review | Show the latest revision in Diff mode. Use the repository viewer's toolbar, file tree, folds, review marks and layout control. Keep the file tree open on the left at desktop width, including for one file. |
| Change review or revision | Replace the file set, origin context and Markdown discussions together. Marks are local to the selected snapshot. |
| Multiple origins, unsupported or missing patches | Disambiguate filenames before constructing the tree. Preserve literal patches and checkout-only notices outside the parser. |
| Close, revoke or switch source | Drop review contents and marks. No stale overlay. |

- **PROVIDER-023**: Opening a provider task shows its description and every current comment from one guarded read of that issue's committed version, or says why not. Loading, no comments, unavailable and lost access read differently. Only the latest read for the open task paints. Closing the task, a source change and hiding the window clear it. A changed discussion on the five-second recheck clears and reads again.
  Required scenarios: gateway-discussion, desktop-states, window-discussion

| Input | Expected |
| --- | --- |
| Open a task whose provider issue has comments | Description, then comments oldest first, rendered as inert Markdown |
| Issue with no comments | The description and a "Comments 0" heading with nothing under it, as on the issue page |
| Provider answers gone or revoked for that issue, or Cedar refuses | "This discussion is no longer available to you." with nothing else |
| Provider unavailable, rate limited, oversized or malformed | "Discussion unavailable." with Try again. Never a partial list |
| An earlier read answers after a newer one started | Dropped |
| Comment added upstream while open | The recheck sees a changed snapshot, clears the list, syncs the checkpoint and reads again. Try again also syncs first |
| Source switch, close or hidden window | No discussion is kept. A hidden window reads again when shown |
| Sync moves the checkpoint at the same source version | The open task and its discussion stay |
| Both `providerDiscussionFor` and `providerReviewsFor` | Invalid request |

Board admission is the grant for the discussion: the description and comments are part of the issue the board already shows. Linked reviews keep their own Cedar action.

The [discussion model](../../../docs/state/services/desktop/workspace/provider-discussion.md) checks these transitions.

## Save provider issues as mirrors

- **PROVIDER-024**: A committed provider page saves each shareable issue as a Nessa mirror, one per registration and handle, in the same transaction as the cursor and under the source version. The board lists saved mirrors after one scope check. A moved issue keeps its mirror, a reused address gets a new one, and only an explicit removal closes one.
  Required scenarios: saved-page, moved-and-reused, local-only-skipped, reclassified-withdrawn, superseded-read, reselect-full-scan, cursor-expired-scan, removal-evidence, stale-page, restart-resume, revoked-list, live-discussion

The small board read every card from the provider twice per list and capped a
board at 32 handles. A real tracker has hundreds of issues under a request
budget, so the board saves what the GitHub mirror saves. Saurav chose this on
2026-12-17 to let GitHub move onto the provider path (#2283).

| Input | Expected |
| --- | --- |
| Page with puts at the current version and cursor | Read each put's content once, then save mirrors, links and cursor together |
| Put of a known handle at a new address | Same mirror, new address |
| Put of a new handle at an address another handle left | New mirror |
| Removal change | Close the mirror and mark its link gone |
| Local-only put | Skipped and counted in the audit record, frees its address from any other mirror, the cursor advances |
| Local-only put of an item that has a mirror | The mirror is withdrawn in the same commit, keeping its id |
| Put whose content read answers `conflict` (changed since the page) | Identity and address applied, cursor advances, last saved content kept (a new item stays out of lists) until the later put for the newer version |
| Put whose content read answers `gone` (deleted or no longer readable) | The mirror is withdrawn as for a local-only put, the cursor advances |
| Missing row, partial page, failed read (`unavailable`, `rateLimited`) | No removal, no cursor move |
| Page read under an older source version or cursor | Dropped |
| Restart with a page in flight | Cursor unchanged, the page is read again |
| Release, then select the same registration again, or `cursorExpired` | Full scan while saved mirrors keep serving. Each scan page saves its puts and stages their handles; the final page closes the scope's mirrors the scan did not put and saves the scan's cursor: same ids, the scan's addresses |
| List | One scope check, release of mirrors in scopes no longer configured, then saved mirrors. Revoked serves none and records the outcome |
| A scope answers `revoked` to a list or a sync | Its mirrors are withdrawn in one commit, keeping their ids, with no provider title, body or labels left in the issue row; the source records `unauthorized`. Access back scans the scope in full and shares the same ids again |
| Opening a mirror's discussion | One scope check, then `provider_read` of the mirror's saved handle and version and a final `provider_visible`, served on that card, which is added to the answer when it lies past the board's first 100 cards. Revoked, gone or local-only answers `forbidden`; a changed version or a failed read answers unavailable |
| A list or sync ends | Its outcome (`complete`, `paging`, `unauthorized`, `unreachable`) is saved on the source under the source version |
| Provider-specific fields | Saved as the provider sent them in `native` and rendered by provider kind. Never interpreted by the gateway |
| Nessa closes or reopens a mirror | Stands until the provider changes the item's status; the provider's change moves the issue through the person moves, never into `working` or `review` |

Shared fields (title, body, normalized status, labels) land in the mirror's
issue row. Comments stay a live read of the opened issue (PROVIDER-023), so a
list never reads a discussion. Each put carries its own classification: a
local-only put is skipped and counted in the sync's audit record, and the
cursor still advances, so one restricted issue never stops a scope.

The [mirror sync model](../../../docs/state/services/gateway/provider-mirror-sync.md)
checks that once caught up the saved mirrors equal the provider's items, that a
handle keeps one id, that active addresses stay unique through a full scan, and
that a closed mirror has a logged removal behind it.

## Providers are MCP servers

- **PROVIDER-025**: A provider is an MCP server that lists the seven `provider_*` tools of the [MCP provider contract](../../../protocol/providers/mcp/README.md) with the contract's own input and output schemas, honours the capabilities its scope opened with, and answers every call with structured content that matches or a typed failure. Its pages advance, replay the same from every cursor it returned, never loosen a put's classification afterwards, and an unknown version answers conflict or revoked.
  Required scenarios: conforming-provider, missing-output-schema, loose-schema, garbage-line, ignored-capability, stuck-cursor, replay-differs, loosened-classification, stale-version-answered

Saurav chose on 2026-12-17 that providers are MCP servers, local over stdio or
hosted, with `ui://` slot pages for provider-specific views, and that GitHub is
the built-in default. The contract stands alone, so the v1 pipe can be deleted
at the switch, after GitHub runs on it. Writes are comments, sent once, as the [writes model](../../../docs/state/services/gateway/provider-writes.md)
checks, and reactions, one write per toggle with a read-back after a lost
reply, as the [reactions model](../../../docs/state/services/gateway/provider-reactions.md)
checks. Slot pages can only comment and react on their own issue, as the
[slot model](../../../docs/state/services/desktop/workspace/provider-slot.md)
checks.

| Input | Expected |
| --- | --- |
| A provider meeting the contract | The conformance kit reports no problems |
| A required tool without an output schema | Refused before any call |
| A listed schema that is not the contract's | Refused before any call |
| A line that is not JSON | Reported, the kit keeps going |
| A write tool answering without its capability | Refused |
| `more` true with the same cursor | Refused |
| Replaying any returned cursor gives another page | Refused |
| `provider_visible` less strict than the put | Refused |
| `provider_read` answers an unknown version | Refused |

The [conformance kit](../../../scripts/providers/mcp-conformance.mjs) runs
these checks against any stdio provider; its tests run it against a reference
provider in each breaking mode. [vectors.json](../../../protocol/providers/mcp/vectors.json)
pins each tool's input and output schema.

## Send comments and reactions to a provider

- **PROVIDER-026**: A comment or reaction for a saved mirror goes to the provider at most once. The gateway checks the link is shared in that scope, the scope's capabilities, the item's visibility at the shown version and the caller's permission, then journals a receipt before the request leaves. A lost reply, an `uncertain` answer or a restart leaves the receipt unknown and nothing is resent; a denied write sends nothing; one reaction per target is in flight.
  Required scenarios: comment-applied, comment-sent-once, lost-to-restart, denied-sends-nothing, one-reaction-per-target, reaction-refused-when-stale, changed-source, settle-only-its-own-receipt, dropped-write-settles-unknown, failed-settle-keeps-the-known-outcome

The [writes model](../../../docs/state/services/gateway/provider-writes.md) and
[reactions model](../../../docs/state/services/gateway/provider-reactions.md)
own these rules. The receipt names the gateway process that sent it, so a
receipt still sent under an earlier process is read as unknown. The caller,
a slot page, shows what the provider says on its next read.

| Input | Expected |
| --- | --- |
| Comment on a shared mirror, provider answers | Receipt applied with the comment's key |
| Reply lost, `uncertain`, or the gateway restarts mid-call | Receipt unknown, the comment is not sent again |
| Caller not permitted at dispatch | Receipt denied, nothing sent |
| Empty comment, or over 64 KiB of UTF-8 | Refused before any provider call |
| A second reaction on a target while one is in flight | Busy, nothing sent |
| Item changed since the shown version | `conflict` answered by `provider_visible`, no receipt |
| Scope opened without the `comment` or `react` capability | Refused as unsupported, nothing sent |
| Project source changed | No link, no receipt |
| Caller drops the write while the provider holds the call | Receipt settled unknown by its guard; the next toggle of that target is not blocked |
| The settle itself fails to save | Caller told unknown; the guard keeps the provider's answer and saves it once the store answers |

## Provider pages on an issue

- **PROVIDER-027**: An issue whose provider offers an `issue.details` page shows it after the description, in the window's MCP Apps sandbox with no network whatever the page declares, as a page instance on the person's connection. The page may only comment or react on its own issue, as the person; the gateway names the target. Another source version, lost board access, a revoked or different grant, or the provider no longer listing the slot ends the instance, and leaving the issue closes it. With no page offered, the plain issue shows.
  Required scenarios: slot-page-sandboxed-and-closed, slot-page-sandboxed-and-closed-webkit, provider-page-writes-once

The [window model](../../../docs/state/services/desktop/workspace/provider-slot-view.md)
checks that only the latest told page paints and every unpainted instance is
ended; the [slot model](../../../docs/state/services/desktop/workspace/provider-slot.md)
checks admission from the live instance only. Gateway socket tests in
`crates/nessa-gateway/tests/product/socket/subscriptions/issue_slots.rs` cover
each way an instance ends, revocation at every provider step included.

With an MCP provider, the saved mirror says which provider item an issue is
and at which version; the provider supplies the rest. `provider_describe`
lists the page, and opening it reads the item (`provider_visible`, then
`provider_read`) and serves `resources/read`. A page's comment or reaction
goes through the PROVIDER-026 writer, so it is journalled and sent at most
once. A new provider version renews the issue's version, so the window opens a
new page instance with the new input. The renew keeps the issue's update time,
but a local write based on the older issue version answers `issue_stale`, as
it would after any other change.

| Input | Expected |
| --- | --- |
| Shared mirror, provider lists an `issue.details` page | Page shown with that issue's scope, handle, version and `native` |
| Provider lists no page, or has moved past the mirror's version | Plain issue, no item or page read |
| Comment or reaction from the page | Sent once through the writer, aimed at the page's own issue |
| The page's own comment moved the item | Next call `issue_stale`, page kept; after the sync the old page ends and a reopened one shows the new version |
| Page closed while its call waits on the provider | `issue_slot_closed`, receipt denied with `refused:issue_slot_closed`, nothing sent |
| Page closed while the receipt is being journalled | `issue_slot_closed`, receipt failed `withdrawn`, nothing sent |
| Provider description classified local-only | No page offered |
| Policy refuses the owner's provider or slot actions | `issue_not_permitted` on open and on calls |
| Second reaction while one is in flight | Refused, nothing sent; the MCP path never answers `pending` |
| Scope revoked, item gone or now local-only | Call refused and the page instance ended |
| Reaction reply lost | `unknown`, nothing resent |

## Live check against GitHub

The mirrors (PROVIDER-024), writes (PROVIDER-026) and slot pages
(PROVIDER-027) are checked against synthetic providers in CI. Before the
switch, `verification/eval/issues/live/github.ts` runs the real
`nessa issue-provider github` under a real gateway against two throwaway
private repositories: issues from both, a retitle, a comment written on
GitHub, a comment and a reaction sent from the slot page and read back on
GitHub, a gateway restart, an issue moved between the repositories, a deleted
issue, and a forced cursor expiry. `scripts/providers/mcp-tap.mjs` sits
between the gateway and the provider: it records each tool call and turns the
next `provider_changed` cursor into an unknown one, so the provider answers
`cursorExpired` and the gateway rescans.

It needs GitHub's GraphQL API and a token, so it runs in GitHub Actions in the
first test repository from `verification/eval/issues/live/github-live-check.yml`,
with the token as the `LIVE_CHECK_TOKEN` secret (Issues and Administration
read and write on both repositories). The token is written to the provider's
own keychain entry, so the provider reads it as it reads a device-flow
sign-in. Every issue the run made is deleted at the end, and the run's steps
go to `target/eval/github-live.json`. It is evidence for the rules above, not
a CI check.

## Shared Product conformance

These supplemental checks exercise PROVIDER-013, PROVIDER-018, PROVIDER-019
and PROVIDER-020 together. The polling fixtures share the same board assertions.

| Scenario | Required observation |
| --- | --- |
| Optional snapshot review | Two issues resolve to one shared review. Preserve revision order, distinct upload identities and the first revision’s anchored Markdown. Denying review reads must leave the issue list intact |
| External polling fixture | Register the supplied executable and scope on a fresh personal project without changing host code |
| Optional write denial | A write-capable fixture yields a real close token. The default Cedar policy denies close before dispatch and records the denial |
| Restart after a partial scan | Resume the committed cursor, retain previous IDs and append exactly one page receipt |
| Revoked or rate limited | Distinct provider codes, unavailable Product sync and read, unchanged checkpoint |
| Interrupted upstream response | Verify the interrupted fixture frame against both complete retries. Silence fails. Commit the resumed page once |
| Move and reuse | The moved item keeps its ID and the new occupant gets another ID |
| Conditional close on the write fixture | Reject conflicting edits, reconcile ambiguous dispatch using receipts and never repeat a pending write |

The [fixture runner](../../../scripts/provider-conformance.py) exercises both
polling sources through the authenticated Product socket. The optional conditional-write profile uses the built-in fake and existing
close socket tests. After a lost reply, reopen the registration and confirm
that receipt recovery and sync expose the applied change after one dispatch. See the
[provider protocol](../../../protocol/providers/README.md) for scope and prerequisites.
