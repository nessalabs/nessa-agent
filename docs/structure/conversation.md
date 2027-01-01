# Codebase structure: Conversation, attachments, and live documents

Back to [Codebase structure](../codebase-structure.md).

## Gateway conversation ownership

First-party phone authorization is [ADR811](../adr/todo/811-owner-phone-authorization.md).
`nessa-gateway-machines/src/device_linking/reach.rs` publishes actual authenticated native
discovery. `composition/native_pairing.rs` publishes a wildcard listener as
`native.advertisedAddress` on the bound port. `device_linking/phone.rs` maps the signed
setup/status DTOs, and `product/owner_phone.rs` supplies current purpose/method/input
admission.
`device_pairing/application/owner_phone.rs` and its infrastructure adapter use
Auth's original-request ledger and the existing activation/expiry/cleanup owners.
`device_pairing/application/read_status.rs` projects exact signed TLS recovery
through the same current original holding owner as read-only pairing.

`conversation/application/owner_phone_policy.rs` retains current signed purpose,
receiver holding and linkage before the shared conversation-access policy may
see a first-party Person. Its Cedar adapter under
`nessa-conversation-stores/src/infrastructure/owner_phone_policy/cedar/` owns only purpose linkage,
method and input restrictions; `access_policy/cedar/` remains the single actual
conversation target and catalogue entry policy owner.
`nessa-conversation-stores/src/infrastructure/usage_limit_policy/cedar/` owns who may change the
gateway usage-limit preference. The source's admitted
reader and caller travel together through bounded catalogue workers. The receiver
profile hash consumes each enforcing bundle's owning sources, so an actual
policy change fences saved read epochs. Server fixtures split mounted discovery,
signed replay/refusal, actual TLS recovery, held late Pair cleanup, native method
effect accounting, catalogue and policy-profile proofs under
`tests/composition/owner_phone*.rs` and `tests/conversation/owner_phone*.rs`.
Review notices receive an application-owned `ConversationMetadataReader` from
product-route composition. Its private repository delegates to the checked
metadata loader, so returned identity is correlated before ownership policy
or publication consumes the record (#918). Unpaired review recipients supply
current membership facts to Cedar's `review.notice` action; paired recipients
retain their conversation-grant admission (#920). Metadata is loaded and
correlated first, then current membership is read immediately before the
synchronous policy decision. A membership read before the metadata await could
retain an admin role after a concurrent demotion.

| Metadata result | Membership when policy is about to run | Review outcome | Regression |
| --- | --- | --- | --- |
| Another identity | Any | Refused before policy | `a_review_notice_refuses_mismatched_metadata_before_policy_or_publication` |
| Correlated live conversation in the same organization | Admin unchanged during the metadata read | Permitted | `review_admission_reads_membership_after_metadata_returns` |
| Correlated conversation owned by someone else | Admin demoted to Member during the metadata read | Refused | `review_admission_reads_membership_after_metadata_returns` |
| Correlated conversation | Membership disabled during the metadata read | Refused before policy | `review_admission_reads_membership_after_metadata_returns` |

An unpaired `review.notice` decision is a selection, not a claim that a socket
received it. `conversation/application/review_notice_selection.rs` owns the
complete checked-metadata/current-recipient/Cedar/independent-audit-acknowledgement
transition. Only that use case constructs an opaque `AuditedReviewSelection`;
product receives its complete typed decision and actual authority revision, not
an unaudited boolean. `review_notice_audit.rs` owns bounded audit admission and
the immutable record shared with that receipt. Admission precedes metadata and
current-session reads. After synchronous Cedar, the admitted owner receives the
complete record without an intervening await; its attempt survives loss of the
publisher that observes it. Product owns whole-candidate validation and UI
admission; it does not reconstruct audit evidence. Recipient identity
and current membership are recorded as facts; the initiator is the system's
review-snapshot refresh, not a person impersonated by that refresh. The decision
retains policy IDs in controlled storage, never in the UI notice.

`ReviewNoticeAudit` and `ReviewNoticeClock` are injected application ports.
`MonotonicReviewNoticeClock` adapts the runtime deadline clock without importing
SDK infrastructure into the application.
`infrastructure/review_notice_audit.rs` implements it with one shared physical
worker, private immutable files, and injected observation time. Acknowledgement
follows file sync and create-only publication, with directory sync where the
platform supports it. On Windows it does not establish directory-entry
durability or survival of arbitrary power loss; the platform boundary is owned
by [local storage](../../crates/nessa-local-storage/README.md). The worker retains the physical write
and its admission slot when an async observer disappears; an observation timeout
does not assert rollback or retry the write. Composition closes the shared
application auditor before polling cleanup and observes all admitted selections
under the existing shutdown deadline. A successful audit drain requires every
transferred decision to be acknowledged and every pre-decision admission to end.
The first failure, a lost transferred task, or the shared deadline keeps shutdown
unconfirmed, including when later work succeeds. Abrupt runtime/process loss can
still interrupt delivery; no crash replay of an unacknowledged record is claimed.
The [shutdown order table](../design/authorized-record-reads.md#review-notice-audit-shutdown-ownership)
owns those cases. Composition supplies one shared auditor and adapter for all sockets.
Paired readers retain their existing `sessions.history` grant policy path; this
audit boundary concerns the new unpaired `review.notice` decision.

| Audit/publication ordering | Owner and result | Regression |
| --- | --- | --- |
| Concurrent filtering seeks admission | Bounded auditor admits before metadata/current facts; no detached task is queued without a permit | `review_notice_audit_admission_is_bounded_before_decision` |
| Publishers disappear while all audit owners await acknowledgement | Owned attempts retain admission; later selectors cannot bypass the bound until an owner settles | `review_notice_lost_publishers_retain_bounded_audit_admission` |
| Metadata is genuinely absent (`Ok(None)`) | Hidden selection may publish an empty snapshot, with no Cedar decision or fabricated audit record | `review_notice_missing_metadata_is_a_successful_hidden_selection` |
| Metadata read fails, including mismatched identity | Typed Unavailable closes with TemporaryUnavailable before any snapshot, Cedar decision or audit record; a new connection can recover without a board change | `review_notice_metadata_read_failure_closes_before_false_empty_snapshot`, `a_review_notice_refuses_mismatched_metadata_before_policy_or_publication` |
| Current-session read fails, including disabled or unverifiable membership | Typed Unavailable prevents a successful empty replacement before Cedar; no fabricated audit record; a new connection can recover without a board change | `review_notice_current_read_failure_prevents_false_empty_snapshot`, `review_admission_reads_membership_after_metadata_returns` |
| Cedar allows or denies, including Unavailable | Full typed answer, correlated target, recipient and system cause transfer synchronously to the audit owner | `review_notice_policy_decisions_preserve_audit_evidence` |
| Acknowledgement is delayed | Publisher waits; no selected allow enters the UI queue | `review_notice_publication_waits_for_audit_acknowledgement` |
| Durable acknowledgement and its deadline become ready together | A ready acknowledgement wins, preserving a confirmed positive selection | `review_notice_publication_waits_for_audit_acknowledgement` |
| Authority changes during audit acknowledgement | Previously audited selection remains evidence; a fresh current-version check rejects the candidate and reselects before snapshot admission | `review_notice_reselects_after_authority_changes_during_audit` |
| Membership is disabled during audit acknowledgement | Current-session validation closes with authorization-lost; no policy denial or disclosure is fabricated | `review_notice_disabled_recipient_closes_after_audit` |
| Different reviews in one candidate used different authority versions | Discard the mixed candidate; every included selection must agree with the final current version | `review_notice_mixed_authority_batch_is_reselected` |
| Board or shared visibility changes during audit acknowledgement | Publisher discards the candidate and filters the current board/shared state before admission | `review_notice_reselects_after_shared_changes_during_audit` |
| Every tentative selection changes before acknowledgement completes | At most three passes, then a typed temporary-unavailable close; no stale snapshot or unbounded retry | `review_notice_continuous_change_has_bounded_selection_attempts` |
| Admitted snapshot waits for UI capacity, then authority changes | Already admitted snapshot may finish; pending version then produces a fresh audited replacement | `review_authority_updates_survive_waiting_publication` |
| Tombstone commits on another connection during the admission read, then membership becomes Admin | The read's transaction keeps the live row with its old revision; token validation rejects it; the deleted row is not published | `a_tombstone_on_another_connection_during_the_admission_read_does_not_publish_to_a_new_admin` |
| Deletion between the metadata read and the authority read, board still waiting | Live metadata is not combined with the new Admin role | `deletion_between_metadata_and_authority_does_not_publish_to_a_promoted_admin` |
| Deletion after Cedar, before audit acknowledgement | The recorded decision stays the pre-deletion allow; the candidate is not admitted | `deletion_after_cedar_before_audit_ack_drops_admission_and_keeps_the_decision` |
| Visibility changes while token validation waits | The board check after that wait drops the in-flight candidate | `visibility_change_during_token_validation_drops_the_in_flight_candidate` |
| Catalogue incarnation replaced and the revision is reused | Token validation refuses the old incarnation; the deleted row is not published | `replaced_incarnation_with_a_reused_revision_does_not_publish_deleted_metadata` |
| Deletion after the frame is admitted, while UI capacity waits | The admitted notice may still be delivered | `deletion_after_admission_still_delivers_the_admitted_notice` |
| Sink fails, panics, or the injected deadline passes | Typed audit failure prevents the snapshot and closes through the independent control lane; cleanup still runs | `review_notice_audit_failure_closes_without_disclosure` |
| Audit fails while the control lane is full | Publisher completion reaches the connection owner through its retained join handle; close admission may fail, but the owner always stops receiving and tears down | `review_notice_audit_failure_with_full_control_lane_ends_connection` |
| Publisher terminates unexpectedly | Connection owner observes completion, requests temporary-unavailable closure and tears down instead of retaining a silent live connection | `review_notice_publisher_panic_ends_connection` |
| Audit clock panics before admission or in an owned attempt | Typed panic failure closes without disclosure, including after the policy answer was transferred | `review_notice_audit_clock_panic_closes_without_disclosure` |
| Publisher/socket disappears after the decision | Admitted audit attempt continues independently to acknowledgement or its bounded failure | `review_notice_audit_survives_publisher_loss` |
| UI queue is full after audit succeeds | Captured evidence remains delivered while publication waits | `review_notice_audit_precedes_ui_backpressure` |
| Response write fails after audit succeeds | Selection evidence stays durable; no claim of confirmed wire delivery is added | `review_notice_audit_survives_wire_failure` |
| Sink failure and socket loss coincide | Audit failure is observed by the admitted owner even with no response observer | `review_notice_audit_survives_publisher_loss` |
| Physical writer outlives its observer or fails | Shared worker retains its slot and owned input until physical completion; failure cannot acknowledge selection | `review_notice_durable_audit_retains_physical_write` |
| Real storage receives allow, forbidden, no-permit and unavailable answers | Immutable JSON preserves the exact typed decision and policy IDs, recipient and target facts | `review_notice_durable_audit_preserves_typed_decisions` |

Audit acknowledgement is not snapshot admission. After every actual decision has
been acknowledged, the publisher checks the selected authority versions against
fresh current authority and checks the board/shared generations. A changed
candidate is reselected; its earlier immutable audit records remain selections,
not wire-delivery claims. A stable check admits the replacement before it waits
for UI capacity. As with other admitted gateway responses, that in-flight
replacement may finish after a later authority change; the pending watch then
filters the next one. No global authority/write mutex is introduced. The 32
audit owners bound admitted attempts across the gateway; their five-second
capacity and acknowledgement budgets bound observation, not metadata reads,
physical writes, or the lifetime of an already admitted UI response.

The waiting-review board's `WaitingReviews` mutex owns notice contents and both
authoritative versions. Mutations advance the corresponding version while that
state is locked; `current`, `visibility` and `is_current` read that state. The
watch channels only project monotonic wakeups after the lock is released, so
notification backpressure cannot split an admission token from its contents or
hold the state lock. A late projection cannot move a watch backwards. Exhausted
versions cannot validate an audited candidate.

| Board ordering | State/projection result | Regression |
| --- | --- | --- |
| Waiting/clear commits while a watch reader blocks notification | Contents and authoritative generation remain coherent; earlier token is invalid; projection catches up after release | `review_board_snapshot_owns_versions_before_notification` |
| Visibility changes while a watch reader blocks notification | Visibility reads and candidate validation observe the authoritative version before wake projection catches up | `review_board_snapshot_owns_versions_before_notification` |
| Concurrent waiting and visibility updates | Each actual mutation advances its authoritative version; final projection agrees | `review_board_concurrent_mutations_keep_monotonic_versions` |
| Older notification arrives after a newer one | Watch remains at the newer version; a waiter on that version remains pending | `review_board_late_projection_cannot_regress_waiters` |
| Source version is ahead of its wake projection | Waiters check authoritative state and use the projection only to wake; a waiter on the current source version does not spin | `review_board_late_projection_cannot_regress_waiters` |
| Either authoritative version is exhausted | Candidate validation fails closed | `review_board_exhausted_versions_refuse_candidate_validation` |

Review admission and retained visibility have separate owners. Cedar owns each
filter decision. `PermissionMemory` owns board generation and the shared
visibility generation for share/unshare changes; the gateway holds it only as
the `ReviewBoard` and `PermissionRuleCatalog` ports, as one `RememberedRules`, in
`crates/nessa-conversation/src/application/permission_rules.rs`, and
`application/contract_tests.rs` runs the same cases on it and on the stand-in
the gateway's tests use. Each authenticated connection
owns its bounded authority refresh and a local watch carrying the observed
committed authorization revision, seeded once from
`AuthenticatedSession::auth_revision()`. That watch wakes only its own review
publisher. The authority behind `AccessReader` owns committed versions, so a new
visibility fact does not require a second list of relevant fields or a policy
cache. A registry-wide mutation can still advance every connection's observed
revision; each connection refilters its own notices once, rather than publishing
another global wakeup. `review_authority_refresh_wakes_only_its_connection`
checks the separate policy-read counts and unchanged shared visibility.

The publisher emits an initial snapshot and then listens to board changes,
shared share visibility and its local authority revision. Each loop marks the
local watch observed before awaited filtering or publication; a version that
arrives during either await remains pending for the next pass. The shared waits
compare the counters captured by that pass. No second copy of a last-published
revision is needed. Closing the local channel ends its publisher. Invalid sessions keep the existing socket-close
path. No additional polling loop is introduced. The earlier retained-visibility
finding exposed a missing refresh notification; its global implementation then
exposed the wrong notification scope. Authority refresh belongs to the connection,
while conversation sharing belongs to the shared board visibility owner.

Regression sources for this boundary live in
`tests/product/socket/review_notice_audit.rs`: actual publisher/connection tests
exercise selection acknowledgement, coherent whole-candidate admission, caller
loss, UI backpressure and wire failure. The same consumer tests drive the real
private-file adapter through physical-write observer loss, failure and recovery.

| Live connection ordering | Visibility action | Published result | Regression |
| --- | --- | --- | --- |
| Admin demoted before first refresh, or after an observed refresh | Local changed revision invalidates | Foreign notice removed; owned notice retained | `a_live_review_publisher_refilters_after_authority_refresh` |
| Same role at a new committed revision, or member promoted | Local changed revision invalidates | Same owned set refiltered, or foreign notice restored by Cedar | `a_live_review_publisher_refilters_after_authority_refresh` |
| Authentication revision or later version unchanged | No local invalidation | No replacement notice | `a_live_review_publisher_refilters_after_authority_refresh` |
| Two sockets observe one registry revision at staggered refreshes | Each wakes only its own publisher | One filtering pass per connection; no cross-connection duplicate | `review_authority_refresh_wakes_only_its_connection` |
| Shared visibility or board generation changes | Existing shared signal wakes both publishers | Each filters the changed shared state | `review_authority_refresh_wakes_only_its_connection` |
| Local version preloaded before first publisher poll, or arriving during metadata await | Capture latest version; retain later pending version | Initial snapshot, then any required fresh pass | `review_authority_updates_survive_initial_and_pending_metadata` |
| Local version arrives while publication awaits capacity | Retain the pending version | Admitted snapshot finishes, then latest facts are published | `review_authority_updates_survive_waiting_publication` |
| Local authority sender closes | End the publisher | No closed-channel spin | `review_authority_updates_survive_initial_and_pending_metadata` |
| Membership disabled after publication | Existing invalid-session close | Typed authorization-lost close | `a_live_review_publisher_refilters_after_authority_refresh` |

Client permission controls capture related IDs through
`packages/nessa-client/src/domain/permission-target.ts` and consume those
opaque targets in `application/client-chat.ts`. Panel effects and control
arguments carry the same target; the desktop gateway source captures it from its
enclosing read. The factory's tests sit beside it, and panel routing/interleaving
tests live in `src/conversation/adapters/store/permission-targets.test.ts`.
See [permission targets](../design/permission-targets.md) for the ordering table and
the distinction between captured intent and server-owned authorization.
[Permission answer receipts](../design/permission-answer-receipts.md) distinguishes
the person's logical remember choice from the mapped provider wire option and
records the settled-answer publication contract.
Question answers use the adjacent `domain/question-target.ts`, including
the immutable published ask rendered by `src/conversation/ui/ask-card.tsx`.
Client regressions sit beside the factory and panel routing tests live in
`src/conversation/adapters/store/question-targets.test.ts`; see
[question targets](../design/question-targets.md) for ownership and orderings.

Client message preparation in `application/prepared-submission.ts` issues copied
`PreparedSubmission` values before effects. `client.chat.send`
(`application/client-chat.ts`) and the older `submit` consume them.
`domain/execution-target.ts` captures read-only conversation/execution intent
for stop/remove from those values or an enclosing view.
`adapters/store/prepared-operation-table.ts` owns the panel's internal prepared
operation table and retention rule; composition's `createPreparedOperationTable`
factory creates one per Redux store. `src/store.ts` injects it into
`adapters/store/slice.ts` thunks and reconciles it on publication, outside
serializable state. Client regressions live in
`presentation/prepared-submission.test.ts`; panel interleavings in
`adapters/store/prepared-operations.test.ts`. See
[prepared submissions](../design/prepared-submissions.md) for ordering and ownership.

`crates/nessa-gateway-cloud/src/external_events/` owns optional inbound event admission.
Its `domain/value_objects` bounds delivery identities, `application` rechecks the
binding's current Auth/Cedar authority and asks the existing durable submit owner,
and `entrypoint` verifies bounded signed HTTP envelopes. It creates no listener;
production composition does not mount it. Tests under
`crates/nessa-gateway-cloud/tests/external_events/` drive loopback HTTP through the SQLite
command store and deterministic SDK execution. See [external events](../design/external-events.md).

The `nessa-gateway` crate (`crates/nessa-gateway/src/`) is the gateway's request
path: the product socket and its routes (`product`), admission, the HTTP server
(`server`), and the gateway's features (webhooks and the rest).
The `nessa-gateway-host` crate (`crates/nessa-gateway-host/src/`) holds host
startup and process lifecycle: environment loading (`env`), cell supervision
(`cell`), the CLI surface (`cli`), service installation (`host_install`), and
process infrastructure (`core`: logging, launch, shutdown).
`nessa-server` is composition: `composition/` reads configuration, wires the
gateway to its stores and features and starts it, `bootstrap.rs` runs the
process, and the binaries live beside them. `infrastructure/` holds the gateway ports that
only the agent program adapter can answer, because no other crate may name it:
[starting a program](../../design/features/agents/agent-programs.md) and running an
account's sign-out. It re-exports the gateway's and gateway-host's modules
under their old paths, so composition code reads as it did. Tests that drive
composition (`composition::cleanup_product`, the restore planner, webhook
delivery through the product cleanup) stay in `crates/nessa-server/tests/`; the
product route fixture they build on is `pub` behind the gateway's
`test-support` feature. The default log filter in `crates/nessa-gateway-host/src/core/logging.rs` names every
Nessa crate the gateway is built from: a filter of named targets drops the rest.

Requests take one way in, [`nessa-gateway-frame`](../../crates/nessa-gateway-frame/src/lib.rs),
once their method has moved to an area. `groups.*` has. `answered_by_areas!` in
`crates/nessa-gateway/src/product/areas.rs` lists the moved ones, and the table
says where each kind belongs.
Its rules are [one way into the gateway](../../design/features/gateway/gateway-call.md);
its chart and model are [Carry one request through the gateway](../state/services/gateway/gateway-call.md).
What an area keeps for one connection, such as a window's view of a terminal, is
in `connection.rs`: [rules](../../design/features/gateway/connection-work.md),
[chart and model](../state/services/gateway/connection-work.md).

The socket itself is `crates/nessa-gateway/src/product/socket.rs`: it runs a
connection and passes its requests on. Beside it in `product/socket/`,
`sign_in.rs` proves who connects, `standing.rs` asks again what that session may
do now, `writer.rs` puts messages on the wire in their order and in time,
`forwarding.rs` sends what the gateway wants to say on its own,
`connection_work.rs` tells the areas that a connection opened, takes their events
for it and tells them it ended,
`passive_reads.rs` answers record reads and `app_mounts.rs` limits the app
calls of one connection.

| Where | What it owns |
| --- | --- |
| `crates/nessa-gateway-frame-core` | With no I/O: whether a failed end may say that nothing happened |
| `crates/nessa-gateway-frame` | `Caller`, `Handle`, `Routes`, `Lanes` and the order a request goes through them. `feeds.rs` keeps the [live feeds](../../design/features/gateway/live-feeds.md): their tickets, limits and ends, which `crates/nessa-gateway-live` serves on `/live`. Its `testing` module, behind `test-support`, has the stand-ins for a handler test |
| `crates/nessa-gateway-live` | The `/live` WebSocket of a live feed: it checks the page, takes the ticket and carries packets until the feed ends. The gateway does not name this crate: `nessa-server` adds its route ([live feeds](../../design/features/gateway/live-feeds.md)) |
| `crates/nessa-gateway-simulators` | The handlers of the `simulators.*` calls and the record of each turn on and off, each repair and each install ([simulators](../../design/features/gateway/simulators.md)) |
| `crates/nessa-gateway-services` | The handlers of the `services.*` calls ([services](../../design/features/gateway/running-services.md)) |
| `crates/nessa-gateway-people` | Handlers for groups, people, owners, organizations (`enterprise`, `org_policy`), statements and share offers (`attest`), links and guest visits (`linking`), credentials and browser login codes (`credentials`), shared work and what an enterprise is offered of it (`sharing`), folders shared with a paired device (`folders`), the grants a paired device or a webhook holds on a chat (`chat_grants`, including `grants.follow` via `GrantsFollow`), giving work to another owner (`transfer`), a guest's session (`guest_session`), vouching for a member who visits another organization (`vouching`) and a team's profiles, connectors and GitHub App (`team`) |
| `crates/nessa-gateway-machines` | `devices` (this computer, as `machines.getOverview` tells it), `workspaces` (cloud accounts and Cloud Boxes: rules, ports and the clouds), `cloud_boxes` (what a Cloud Box needs of conversations and sockets), `agents` (which agent programs are here, their accounts, launches and versions), `compute` (the two rented-compute accounts), `remote_gateways` (the gateways on other computers that were added over ssh), `away_keys` (the keys lent to machines made for a thread, who may use them, and the lent key in memory) and `agent_warm_up` (an agent's first launch). `cloud_accounts` answers the requests about Boat, Agent37 and the choice of cloud, `team_setup` those that set up a team gateway in AWS, `rented_machines` those about rented computers, `agent_accounts` those about a person's accounts for an agent, `this_computer` `machines.getOverview` and `machine_folders` `machineFolders.` (the folders of the computer the gateway runs on). `kept_remotes` answers `remoteGateways.`, `cloud_box_methods` `boxes.`, `peers` `peerGateways.`, `device_linking` `pairings.` and `phones.`, `local_vault` `vault.`, `budgets` the limits and the spend read against them, `usage_summary` `usage.getSummary` and `model_accounts` the model keys. `agent_programs` answers `agents.`, gives the readiness and changes that the gateway asks for through its port, and owns `agents.follow` (`agent_programs/follow.rs`, `AgentsFollow`) through `OpensFollows` |
| `crates/nessa-gateway-chat-work` | The handlers of `sessions.getWork`, `sessions.addWork` and `sessions.undoWork`: a chat's work added to its project and taken back. `nessa-server/src/composition/sessions_area.rs` gives it the door; the work is `nessa-conversation`'s to allow and `nessa-away`'s to carry ([rules](../../design/features/gateway/chat-work.md)) |
| `crates/nessa-gateway-project-files` | The handlers of the `projectFiles.*` calls and `projects.listBranches`: a project's folder listed, searched and read, and the branches of its repository. `conversation_service.rs` asks who may read the project; the reading is `nessa-changes`' ([rules](../../design/features/gateway/sessions-area.md)) |
| `crates/nessa-gateway-project-tools` | The handlers of the `projectTools.*` calls: what a person chose for the tools beside their chats, and their answer to an agent's suggestion ([rules](../../design/features/gateway/project-tools.md)) |
| `crates/nessa-gateway-timers` | The handler of `timers.press`, a press on a timer in a chat ([timers](../state/services/gateway/view-timer.md)) |
| `crates/nessa-gateway-sessions` | Handlers for sessions and projects: turns, answers, reads, attachments, reviews, decisions and voice. `area.rs` puts the area together; `door.rs` asks who may touch a chat and `standings.rs` what a caller is now; `product/chat_access.rs` and `product/call_access.rs` in the gateway answer the door; `reading` asks `product/chat_views.rs` for a person's view and list, and `webhook_places` asks `nessa-server/src/composition/sessions_area.rs` (backed by `nessa-webhook-delivery/src/webhooks/places.rs`); `voice` keeps the voice key and the calls; `conversation_service` is the only folder that knows the service, `stand_ins` and `contract_tests` are behind `contract-tests` ([rules](../../design/features/gateway/sessions-area.md)) |
| `crates/nessa-gateway-work` | The handlers for the Library's artifacts and folders, for MCP servers, for what a plugin's window asks, for GitHub (including `github_relay` live-event catch-up and inbox) and for a plugin's records, and the store and the audit of plugins. Its handlers for what is inside an artifact, for issues, providers and plugins move here one by one ([work area](../../design/features/gateway/work-area.md)) |
| `crates/nessa-github-access` | What connecting, keeping and ending a GitHub sign-in does, for a person and for a team's app, and the ports it needs ([work area](../../design/features/gateway/work-area.md)) |
| `crates/nessa-installed-apps` | What installing, updating, setting up and removing a plugin does, and the ports it needs ([work area](../../design/features/gateway/work-area.md)) |
| `crates/nessa-gateway-cloud` | Handlers for Nessa Cloud: the account (`methods/account.rs`), webhooks, pages, copies, the devices of the account and live documents. Each group has a struct with its ports and its routes, `methods/its_person.rs` asks whose account it is, and `methods/refusal.rs` says whether a change may have happened. Pages, copies and the account key each have a `refusals.rs` that gives a reason its code. `nessa_cloud/`, `live_docs/` and `external_events/` are what the handlers work with. The gateway does not name this crate: `nessa-server/src/composition/cloud_area.rs` hands it the area's routes, what the area does for a connection, and what it hears when the vault opens ([cloud area](../../design/features/gateway/cloud-area.md)) |
| `crates/nessa-gateway-desk` | Handlers for sign-in, the server itself, the browser, terminals and previews. `terminal_methods/` answers the `terminals.` methods, `gateway_methods/` the `gateway.` ones, `window_methods/` the `window.` ones, `browser_pages.rs` what the desktop's browser has open and visited ([browser pages](../../design/features/gateway/browser-pages.md)), `bookmarks.rs` the person's bookmarks ([bookmarks](../../design/features/gateway/bookmarks.md)), `reminders.rs` the chats a person set aside ([reminders](../../design/features/gateway/reminders.md)), `local_pages.rs` one request to a page that runs on the computer ([local pages](../../design/features/gateway/local-pages.md)), and `references.rs` a chat an app asks to have opened ([desk area](../../design/features/gateway/desk-area.md)). `terminal/` is the person's terminals ([terminals](../design/terminals.md)); its engine runs in `nessa-terminal-helper`, which names this crate and not the gateway. `host_client/` is `nessa host`, which sets a gateway up on another machine over SSH. Its arguments are read by the gateway's command line. The gateway does not name this crate: `nessa-server` hands it the area's routes and the `/preview/{channel}` WebSocket |
| `crates/nessa-local-pages` | One HTTP request to a page that runs on this computer: `request.rs` what may be sent, `answer.rs` an answer in parts that fit a message, `kept.rs` how many are kept and for how long, `infrastructure/` the loopback connection and the ports this process listens on ([local pages](../../design/features/gateway/local-pages.md)) |
| `crates/nessa-relay` | Out-of-band TCP relay (`relay`, `nessa relay serve` and gateway relay accept legs) and HA leader relay (`leader_relay`, standby forwarding and leader endpoint) adapters |
| `crates/nessa-sandbox-host` | Sandbox runner hub (`sandbox_runner`: WebSocket route, runner frames, egress policy, turn-token/git-credential minting, MCP channels, and runs) and local team host (`local_team`: turn gate, unix-socket token helper, and local team runs) adapters |
| `crates/nessa-webhook-delivery` | Outbound webhook delivery adapter (`webhooks`): admission against current credential and share facts, principal share, canonical record source, and the serial `WebhookRuntime` that drives delivery |
| `crates/nessa-host-release` | Which Nessa build another machine may install: the signed manifest of a release, checked against the updater's key. `nessa host` and Cloud Boxes both ask it, and it reads no network |
| `crates/nessa-processes` | What the operating system says about a process: its parent, start, account and folder; and a process with everything it starts as one group: held until it is recorded, asked whether it still runs, and ended |

```text
Request ──Lanes──▶ Admitted ──Gate──▶ Caller + params ──Handle<M>──▶ answer or refusal
                                                                           │
                                                       Wire ◀──one message─┴─one record──▶ Ends
```

The frame has three ports and the gateway supplies them. `Gate` reads the session
again and asks Cedar, once for each request. `Wire` makes the message. `Ends`
keeps the record of how a request ended.

`nessa-server` puts an area together and hands its `Routes` to `nessa-gateway`,
which never names an area's handlers. Until a file's handlers have moved, they
name the area's use cases, listed as `toRemove` in
`scripts/architecture/crate-layers.json`. An area holds only the ports it uses and never depends
on another area. It decodes nothing, limits nothing and asks no policy: the way
in did that before a handler runs. `nessa-gateway` still answers
the methods that have not moved.

A lane is a pool of places shared by every socket, kept apart so one kind of
work can't hold up another:

| Lane | Why it is apart |
| --- | --- |
| Controls | What ends or answers work is never behind ordinary requests: closing, stopping, cancelling and answering a turn, reading a long review or question before answering it, releasing an app, and ending an enrollment |
| Record reads | A read of a record may wait on the disk or on its pending reply |
| Upload begins | Beginning an upload sweeps tickets, reads holds and writes audit records |
| Artifact reads | A range may wait for the file store's own read slots |
| Change reads | git runs over the owner's repositories and may be slow |
| Deletions | A delete may start the agent to ask about its record of a session, and take minutes |
| App calls | No pool in the frame: the conversation service counts them and holds each until it ends |

[`nessa-agent-core`](../../crates/nessa-agent-core/src/fate.rs) owns what became of
a message sent to an agent: whether the agent may have been given it, and whether its
work is owed. `fate` folds one message and the turns that resumed it, one saved step
at a time, with Kani proofs in `src/fate_proofs.rs`; `messages` adds what later
messages do to it and forgets the ones that can change nothing. In nessa-agent-ports,
`agents/saved_turns.rs` reads saved records as those steps, and `agents/faults.rs` says
which failure can pass; `agents/resumption.rs` in nessa-agent-engine acts on the answer. The comparison
of whole records with single steps is
`crates/nessa-agent-engine/tests/application/agent_execution/fates.rs`.

[`nessa-conversation-core`](../../crates/nessa-conversation-core/src/selection.rs)
owns the pure decision to accept a native model change, recover its effect,
hand the chat to a new session, or keep the prior model. Its Kani proofs
live in `src/selection_proofs.rs` and its exhaustive table test in
`tests/selection.rs`. The conversation service gathers facts and carries out
the decision under the submission lock. It also owns
[`ConversationId`](../../crates/nessa-conversation-core/src/conversation_id.rs), so the
crates that store files, artifacts and webhook deliveries by conversation name it
without the wire contract.

`nessa-changes` answers in its own types and reads a repository only through its port
`RepositoryReader`. `nessa-changes-git` is that port over the `git` program and plain
file reads; only nessa-server names it. What the wire says about a change, and the
published shape a guide must fit, are in nessa-conversation's `changes_wire`, which the
gateway and the agent tools both use. Its `SchemaGuideShape` is the port `GuideShape`.
The guides themselves are kept in nessa-conversation-stores' channels store, so backups
and erasure carry them.

`nessa-chat-ports` (`crates/nessa-chat-ports/src/lib.rs`) sits in the `ports` layer and
owns the narrow contract between `nessa-conversation` and extracted chat parts:
`ChatFacts` (admission, shared `OwnerMoves` steady hold, retirement, clock, running status,
lease-bound write execution, folder, owner lookup, policy admission, library listing,
project owner, listed projects, writing app) and `ChatParts` (owner change, chat deletion,
project leave, owner deletion, view decoration, linked artifact reads, revision/app-save
hooks, and project-emptiness hooks), plus `FolderFiles` and `ArtifactKind`.

`nessa-chat-artifacts` (`crates/nessa-chat-artifacts/src/`) sits in the `use cases` layer
and owns `ChatArtifacts`: artifact storage, comments, library listing and facets, folders
and places, live document saves, agent file publishing/editing/reading, and the wire
helpers `artifact_wire` and `library_wire`. It depends on `nessa-chat-ports` (never
`nessa-conversation`) and implements `ChatParts` over `Arc<dyn ChatFacts>` (answered by
`ChatFactsHost` in `nessa-conversation`, keeping zero `Arc` cycles).

The `nessa-conversation` crate (`crates/nessa-conversation/src/`) groups durable
conversation ownership and access (domain) and shared Agent orchestration
(application), with what they lean on: the MCP servers a conversation's agents reach (`mcp_servers`,
whose HTTP route is in nessa-gateway), the desktop
runtime's retirement, the timer, and the lease protocol fingerprint (`env`).
nessa-server and nessa-gateway re-export it as `crate::conversation`; adapters
over nessa-server's own `config.json` lock (`composition/pool_settings.rs`,
`composition/boat_runtime_settings.rs`) stay there. Its tests live beside it in
`crates/nessa-conversation/tests/`; the fixtures nessa-server's tests share are
`pub` in nessa-conversation-stores behind its `test-support` feature, and the
test hooks they call are behind nessa-conversation's. A change to the gateway's routes or composition no longer rebuilds the
conversation code.

`nessa-conversation-stores` (`crates/nessa-conversation-stores/src/infrastructure/`)
answers that crate's ports: the metadata, grant, message and rule stores, the
audits, the Cedar policies and the environments agents run in. Only nessa-server
names it in a program. It uses nessa-conversation's public items, and
`crates/nessa-conversation/src/for_stores.rs` holds the few made public for it.
Tests of nessa-conversation that still need a real store take the crate's
`src/shared.rs` in under `cfg(test)`, because a dev-dependency would build that
crate twice, with two sets of types. `scripts/architecture/crate-includes.json`
counts those files and the number only falls. The stores' own tests are behind
the `own-tests` feature, so they run in their crate only.

`nessa-mcp-servers` (`crates/nessa-mcp-servers/src/`) is the `use cases` crate for stored
MCP server rules, stand-in admission, resource ticket digests, team stand-in sessions,
and `McpServerSettings` over its ports (`application/ports.rs`, `application/settings.rs`,
`application/team.rs`, and `domain/`).

`nessa-conversation-local` holds what those ports need from this computer apart from
the stores: `mcp_servers/infrastructure/` (the relay, built-in server loop, conversation
grants, stored server config store, live set, inspector, resource ticket store, team
relay, session apps, and tool UIs), `mcp_servers/config_files.rs` (`config.json` and its
lock, both opened without blocking and refused unless they are regular files),
`mcp_servers/settings_audit.rs`, `mcp_servers/relay_socket.rs` (the relay's Unix socket,
whose `<socket>.lock` decides which gateway holds it, and the `mcp-relay` command's end),
`mcp_servers/http.rs` (HTTP to a remote MCP server) and `desktop_runtime/` (the retirement
files). Only nessa-server names it (and tests in `[dev-dependencies]`). So
nessa-conversation and nessa-gateway open no MCP socket and keep no MCP infrastructure
file of their own, and a change here compiles only this crate and nessa-server again.

The conversation service (`crates/nessa-conversation/src/application/service/`) has one
folder per use case. A new method goes with the use case it serves. `service.rs` keeps
what all of them share: the service's state, how it is built, and who may see a chat.
State that one use case alone needs is in that folder's own struct, such as
`SendingState` in `service/sending.rs`. Its fields are private to the folder, so another
use case asks through a method and the compiler refuses anything else. `Inner` in
`service.rs` holds only what two or more use cases need.

| Folder | What it does |
| --- | --- |
| `creating/` | Makes a chat, its threads and its first agent: who it is, how it talks, where it runs |
| `sending/` | Takes a message to its turn and the turn to its end: receipts, schedules, notes, reports, carrying on after a restart |
| `tools/` | Answers what an agent or an app calls during a turn: browser, folders, terminals, windows |
| `reviewing/` | Asks the person and keeps the answer: decisions, project rules, auto-pick, voice |
| `sharing/` | Lets other people, teams and apps use a chat, and keeps a team's profiles and connectors |
| `moving/` | Changes a chat's agent, model, folder, channel or owner, and keeps the channels themselves |
| `ending/` | Ends what a turn started and parks idle agents. The Stop command is a turn's own, in `sending/mutation.rs` |
| `reading/` | Lists, names, archives, follows and reads chats, their folder's changes with the guide to them, and what the gateway is doing |
| `publishing/` | Thin `ChatParts` bridge, session-coupled `revise`/`save_for_app` facades, and `publish_page` |

The conversation's summary,
the bounded view and its projection, catalogue metadata and the read-scope checks
are the read model in `crates/nessa-session-view/src/`, which a device
reads with too; the projection's tests drive the service and stay in
`tests/conversation/projection.rs`. A conversation reopens on its committed agent unless the selection owner authorizes a pending handoff after audit, so
`composition/agent.rs` builds fixed providers for configured bundled agents.
`composition/opencode_profile.rs` owns one static OpenCode decision shared by
configured/default selection, image limits, readiness, and provider creation.
Packaged composition either selects the Opencode program `HostRuntimes`
resolved, with a stage-scoped API key, or refuses the policy; standalone composition preserves its explicit
command, arguments, model, tools and budgets and captures `OPENCODE_API_KEY`
once when composition starts. `composition/current_agent.rs` joins that static
decision to a fresh launch and credential observation for each readiness call
and cold slot. Packaged observations resolve the program `HostRuntimes` found and the current
stage-scoped API key; standalone observations retain the captured environment
credential. An existing live slot keeps the generation and executable-use
authority it already owns. `SessionAgentSource` is the application port
between those decisions and the service. Yesterday's
conversations still reopen on their recorded agent even when it is not today's
default. `product/conversation.rs` builds a person's view and list;
composition supplies the agents, storage and audit.
Passive physical record reads follow a separate path in this conversation
context: `application/record_read/` invokes fresh receiver admission before
SDK metadata identity lookup, and `infrastructure/record_read/` checks the
owner-produced exact scope, opens one expected SDK source per operation, and
joins its worker on a tracked thread before storage shutdown. Composition
`root.rs` owns the ordered cleanup report; `core/shutdown.rs` carries typed
reader deadline/drain and conversation cleanup failures back to the process. The product
`record_read/` codec validates pages through sync-engine and caps encoded
replies; `product/socket.rs` reserves independent record capacity. Physical
source work retains its ownership until joined. Delivery ownership ends after
encoding and size checks, before the first sink call, or when the response drops
([R61 and R64](../design/authorized-record-reads.md)). The existing
one-per-socket permit is shared with that physical lease, so delivering a read
timeout cannot admit another source while the original worker remains live.
`nessa_local_storage::read_workers` owns
tracked blocking source threads, sticky faults and the retained join-all drain
used by record/catalogue infrastructure and attachment range reads. It grants no
source permission or socket capacity. Its lifecycle tests live beside it in
`crates/nessa-local-storage/src/read_workers/tests.rs`; record-specific admission tests stay with their
source adapter. Attachment adapters consume this owner when activated.

`conversation/application/service/sending/scheduled_messages.rs` owns continuation planning and delivery; `infrastructure/scheduled_messages.rs` and its SQL dataset own preference receipts, history fences, and per-selection-request causal invalidation. The submitting fence also retains bounded command identity and the canonical digest shared with ordinary submit. Deletion scrubs payload and grant identifiers while retaining these non-content facts for exact command-receipt recovery. `service/moving/model_changes.rs` and `service/moving/handoffs.rs` commit invalidation before marking a model or agent selection applied. The invalidation kind keeps model and agent requests in distinct namespaces; an old request retries its recorded invalidation rather than targeting a later limit. The dataset is new in #1075 and stays at version 1; earlier development copies are recreated, without a migration.

The scheduled-continuation application and durable-adapter recovery regressions
live in `crates/nessa-conversation/tests/conversation/scheduled_messages.rs`, loaded by
the service module so they can force its lease and retry boundaries.

Conversation handoffs use `conversation/application/service/moving/handoffs.rs` for
switch and fork orchestration, `application/agent_switches.rs` for the durable
switch contract and selection resolver, and `infrastructure/store/agent_switches.rs`
for its metadata journal. `service/creating/opening_resources.rs` keeps a failed
opening's lease, agent and actor until `application/environment.rs` confirms
release and the end records. `service/reading/history.rs` reads committed history through the
first observed head for settlement, command replay and artifact lookup. Tests
in `tests/conversation/model_changes/committed_history.rs` and the gateway
socket tests share the record-backed fixture in `tests/conversation/cold_history.rs`.
A native fallback transfers the request from
`model_requests` to `agent_switches` in one transaction. The service tests
live in `tests/conversation/model_changes/selection.rs` and
`tests/conversation/handoffs.rs`. Reopen and fault injection checks live in
`tests/conversation/store/model_changes.rs`. Guarded team admission is tested
in `tests/conversation/team_profiles.rs`. The gateway checks the wire envelope
in `crates/nessa-gateway/tests/conversation/wire_model_changes.rs` and socket
replay in `crates/nessa-gateway/tests/conversation/gateway_selection.rs`. SDK `application/agent_execution/sessions/handoffs.rs` owns handoff
identity, folding, and carried-history assembly; domain
`agent_execution/prompts/value_objects/carried_history.rs` owns bounded carried
values, including typed agent origin for copied inputs. Snapshot `agent_source.rs`
shares source serialization between initiation and carried history. Public origin
rejection tests live in `tests/infrastructure/session_storage/authorship.rs`.
The [handoff design](../design/conversation-handoffs.md)
maps these owners to their regressions; usage-limit invalidation belongs to
the existing scheduler owner before an applied switch is committed.

`conversation/application/metadata_target.rs` correlates existing metadata loads and creation acknowledgements with the requested identity before ownership, selection, grant admission or effects. Created receipts additionally match the admitted full immutable proposal; Existing retains original creator evidence. Current mode intent/terminal/retirement tests live in `tests/conversation/approval_mode.rs`, with unchanged-preset publication/recovery in `tests/conversation/approval_mode/unchanged.rs`; creation receipt tests in `tests/conversation/creation_metadata.rs`. Projection owns selection/runtime replacements and their revision; no display-history or paging API is added.

Named record-read owners: `conversation/application/record_read/read.rs` owns passive read orchestration, its port/types, and the step and time budgets a cold read gets; `nessa-conversation-stores/src/infrastructure/record_read/source.rs` owns tracked read lifecycle, `operation.rs` owns physical execution, both over the `RecordStreams` port, so a program build does not compile the conversation stores again after a change to the session store; `product/record_read/dispatch.rs` owns routing and typed outcome presentation, with `wire.rs` the codec. Their mod.rs files contain module documentation/declarations/reexports. Infrastructure tests live under `tests/conversation/record_read/`.
`product/following/` holds the gateway's side of every follow ([its rules](../../design/features/gateway/following.md)): `connection.rs` a connection's follows and their limit, `outlet.rs` and `delivery.rs` the frames the single writer in `socket.rs` takes, one in flight per follow, `writing.rs` writes one of them, and `access.rs` asks who may read. Session follow sources live in `crates/nessa-gateway-sessions/src/following/`: `view.rs` is the source of a chat's view, read through the same fold as `sessions.get` ([its page](../state/services/gateway/follow-view.md), [what a view shows](../design/record-subscriptions.md)), `turn.rs` that of how one message stands ([when it has ended](../state/services/gateway/turn-end.md)), `list.rs` that of the chat list ([its page](../state/services/gateway/follow-list.md)), and `trying.rs` waits for a busy store. `conversation/application/live_changes.rs` wakes a reader on live facts that are not records. The client side is `packages/nessa-client/src/application/following.ts` and `connection-follows.ts`, with one small file per followed thing in `presentation/`. Socket tests are `tests/product/socket/following/`, with paired reads in `tests/product/socket/subscriptions.rs` and scoped-list privacy tests under `subscriptions/paired_lists.rs`; `paired_lists/stress.rs` owns seeded catalogue histories and `paired_lists/settlement.rs` gates final reply-summary publication to test their completion boundary. The desktop workspace's gateway source (`src/desktop/workspace/adapters/gateway/gateway-source.ts`) follows chats this way and polls nothing.

Usage-limit preference commands in the workspace source and classic panel's
`src/conversation/adapters/gateway/effects.ts` complete after their existing
follow owners apply fresh snapshots, each from a view told after the command. Workspace ordering regressions live in
`gateway-source-usage-limit.test.ts`; panel regressions stay in `effects.test.ts`.

`crates/nessa-gateway-sessions/src/following/events.rs` is the source of a chat's saved events. `conversation/application/service/reading/event_read.rs` owns target admission, shared `EventProgress` correlation of reader outputs with their start/prior checkpoint, and the metadata-only projection from the SDK reader; it never opens an Agent. Event consumers share that continuity validator before publishing data or retaining checkpoints. Socket regressions are `tests/product/socket/following/events.rs`; shared continuity and projection regressions are `tests/conversation/event_read.rs`.

Share grants ([share grants](../design/read-grants.md)): `conversation/domain/value_objects/share_access.rs` is what a grant lets its holder do — a capability set (`read`, `read+comment`, `read+comment+drive`) and, for drive, constraints checked for shape and size; `conversation/application/share_grants.rs` owns whether a reader may read a conversation — a session whose credential `PairedDevices` names as a paired device reads only what it was granted, whatever its capabilities, and an owner's phone is not one — and the owner's share commands; `nessa-conversation-stores/src/infrastructure/store/share_grants.rs` keeps the grant table and its journal in a separate versioned grant file attached to the metadata connection and states the one SQL predicate the catalogue pages with; `product/read_access.rs` asks it for `sessions.get` and every view subscription batch, admits a device's grant-scoped list and observation while preserving peer refusals. `nessa-gateway-people/src/chat_grants` answers `grants.set`, `.unshare`, `.shares` and `grants.follow` (`follow.rs`, `GrantsFollow`), mapping capabilities and constraints between the wire and the domain; `composition/areas.rs` in the server gives it the registered webhooks. A Drive turn proceeds only while `hold_revision` still finds that grant at the admitted revision. The permit is that `(conversation, receiver)` pair and is removed when the last one drops. A native steer drops the first permit after the save, compares the revision again, and keeps the second until the provider operation starts, releasing it before the response wait.
The live slot owns a prepared SDK `Agent` before provider attachment. It captures
caller-attributed attachment authority, returns create/read/queue commands without
waiting for runtime readiness, and retains one bounded task that joins readiness
before starting the SDK-owned attachment. The SDK scheduler remains the only queue
on both sides of attachment. Replacement views project its `Waiting` and `Starting`
phases as `starting`, and retain typed, bounded late attachment failures.
Tests follow those responsibilities under `crates/nessa-conversation/tests/conversation/`.
A message retains image and uploaded-file references by digest, never inline
file bytes: the service asks its
`ConversationAttachments` port whether this conversation holds each one before it
accepts the message, and `close` releases what the conversation holds in the
closer's name, reporting a failed release without hiding a failed agent close.
The [attachments context](#attachments) implements that port.
A message may also point at files already on the execution machine by path.
For these linked files nothing is uploaded, so there is no hold to check
and no ownership to verify, and the whole of what the gateway checks is that the
path means the file that was chosen, through the SDK's `LinkedFile` — absolute,
no control character, no component that a URI would drop or resolve away. It
checks nothing about the markdown link the agent is handed the path inside;
`prompt_content.rs` owns that, by encoding the two strings it interpolates
rather than by naming characters a path may not hold. What it records instead is who
pointed the agent there — `ConversationFileLinkAudit` and its
`DurableConversationFileLinkAudit` adapter, one record per conversation and
submission, committed before the message is admitted and written only for a
submission the agent has not already seen — a repeat is the SDK's to settle, and
recording one would let a conflicting retry write evidence naming paths it never
delivered. The record is evidence of the naming, which is intent: not a read,
not a delivery, not even an admission. A sink that cannot take it refuses the
send, and a sink already holding different paths for that submission refuses it
too. See [ADR 0013](../adr/done/0013-files-by-path-not-by-payload.md).
A list of conversations is read without opening one, and without reading anybody
else's: `sessions.list` asks `ConversationListing` for the caller's own
conversations, newest first and one past the bound. `sessions.listAll` asks
the same store's catalogue, one page at a time in creation order, when that
list is not the whole catalogue. The page size is the catalogue's. It does not
raise the list bound, and it does not open a provider. `LocalConversationStore`
(`infrastructure/store.rs`) answers it, and is the repository and the
`ConversationSummaries` store too: ownership records, tombstones and summaries are
tables of one private SQLite file, `conversations/metadata.sqlite3`, defined
once in `infrastructure/schema.sql` and opened by `crates/nessa-data`
([ADR 196](../adr/done/196-conversation-metadata-database.md)).
Its `export_facts` reads that file with the access-grants file attached: live
grants, and grants whose latest journal row is a revoke.
A waiting decision in `owner_decisions` links an attempted answer to its
execution and caller. `application/service/tools/agent_tools.rs` reconciles that
link with committed SDK history under the summary lock. The command
coordinator owns [replay](../design/agent-thread-tools.md).
The receiver journal is a different file, `receiver-access/receiver-access.sqlite3`
under the namespace: retirement treats `conversations/` as conversation data,
so the journal is not kept there.
The same store implements `ConversationCatalogue` for owner-scoped current
metadata reads. Its per-owner head and per-conversation creation/change revisions
are committed with the visible write; a retained tombstone is a catalogue deletion
marker. The finite pass order is in [conversation catalogue](../design/conversation-catalogue.md).
`application/catalogue_watch.rs` owns payloadless owner-scoped change interest,
which only wakes the follows of a list;
`infrastructure/catalogue_changes.rs` bounds and coalesces actual registrations.
`LocalConversationStore` publishes after visible metadata transaction commits,
inside the retained blocking owner. SDK `sessions/committed_changes.rs` and
`session_storage/record_changes.rs` separately own record interest and publish
outer save completions and reset receipts. Neither producer starts
a read or changes receiver progress. [Committed change watches](../design/committed-change-watches.md)
owns their registration/recheck and accounting contract. Their one consumer is
the product socket's follows (`product/following/`), which
register them as wake sources.
`infrastructure/catalogue_source.rs` adapts that port to sync-engine's
`CatalogueSource` through a bounded blocking worker bound to one authenticated
caller and exact scope. The worker owns a Tokio runtime so metadata reads can
use a blocking slot independently of the caller. Its stream ID derives from
that caller's organization and principal; linked transport belongs to #260.

A summary holds each conversation's title, last line said and time, derived by
`domain/value_objects/conversation_summary.rs` — the one
owner of those rules — when a message is accepted and when a reply completes. A
summary is a projection, so a failed write is logged and the command stands; the
`archived` flag it also carries, and a title a person renamed it to, are a
person's decisions, so `archive`/`unarchive` and `rename` fail visibly instead. `delete` is a consequential transition: a tombstone the
repository owns (a `deletions` row) fences the identity before the agent
is stopped, a `ConversationDeletionAudit` record (`infrastructure/deletion_audit.rs`,
`audit/deletion/`) is committed before history is erased, and the SDK record history is
erased under a lease the delete holds. Before that, the agent is asked to delete
its own session: `ProviderSessionErasers` (`application/provider_sessions.rs`) is
the one authority, a registry keyed by agent and filled at one site in
`composition/agent.rs`, and each agent's handler lives in its own SDK module
(`claude_acp`, `codex_acp`, `opencode_acp`) over the shared ACP exchange in
`acp/sessions/deletion.rs`. The ownership record and every audit store
are kept; see [ADR 182](../adr/done/182-conversation-deletion.md).
The floating panel uses injected conversation effects and the client; neither
owns SDK scheduling. Its `application/saved-tabs.ts` restores durable references
with fresh local identities from the existing allocator; old callbacks retain the
retired tab name ([local tab lifetimes](../design/local-tab-identities.md)).
See [gateway chat](../guides/gateway-chat.md).

Image input follows the same split. `@nessa/client` owns the wire: the
`AttachmentUploadTransport` port in `ports/attachment-upload.ts`, its
`fetch` adapter in `transport/`, and `application/client-files.ts`. The
conversation vertical owns a draft file's upload state and the
`stageAttachment` effect, which answers with the reference the gateway stored;
the panel owns the original bytes and the order of one upload. Image conversion
and its limits belong to the gateway, so no TypeScript module scales, converts,
or compresses an image. A test outside a context imports that context's
`testing.ts` — the store's commands, the scenario substitute, typed errors, and
the pure parts of the barrel — rather than its internals, and mocks the barrel
with it when the barrel's components cannot be resolved.

## Attachments

[Phone file uploads](../design/phone-file-uploads.md) describes #1149's stored
references and dispatch boundary. SDK `prompts/value_objects/uploaded_file.rs`
owns original-file identity and bounds; `providers/input_files.rs` defines the
resolver port. `ProviderSession` prepares only the delivery copy. The server's
`conversation/application/input_files.rs` owns lease-scoped orchestration and
truthful automatic-delivery evidence; `nessa-conversation-stores/src/infrastructure/input_files.rs`
implements retained local placement. SSH reuses the existing lease fetch/inbox.
Both phone journals and product views retain original references. SDK lifecycle
WorkPermit remains the sole authority for preparation cancellation and native handoff.

The phone file-input adapter separates capability dispatch in
`crates/nessa-conversation-stores/src/infrastructure/input_files.rs` from Unix
retained-handle placement in `input_files/unix.rs`. The selected shared workspace
root is acquired by `nessa-local-storage::PrivateDirectory::open_shared_root`;
its locator ancestry stays caller trust, while root ownership and binding remain
checked. Private delivery-copy tests live in
`crates/nessa-agent-domain/tests/domain/agent_execution/uploaded_delivery.rs`.

`crates/nessa-app-package/` validates held static app packages and owns the
portable manifest contract. The JSON reader is in `infrastructure/manifest.rs`.
`domain/static_package.rs` requires canonical asset paths, an exact declared
HTML entrypoint, and matching byte counts and SHA-256 digests. The owned record
uses the validated extension app identity from `nessa-types` and preserves the
verified bytes. See the [package contract](../../crates/nessa-app-package/README.md).

`crates/nessa-artifacts/` (crate `nessa-artifacts`) owns artifacts: their
versions, their bytes, the chats that link to them, the answer each request was
given and the record of every change. `application/store.rs` is `ArtifactStore`,
the order of steps between two ports it owns: `ArtifactRecords`, one database
transaction per change, and `ArtifactBytes`, one file per version under a name
used once. `infrastructure/sql/` is the records on SQLite and Postgres through
`nessa-data`, `infrastructure/files.rs` the bytes in a private directory. Behind
the `test-support` feature, `infrastructure/memory/` stands in for both and
`infrastructure/faults.rs` makes either port slow, offline, deposed, malformed,
absent or unsure of its outcome. `domain/comments.rs` is what a comment may be
and how a page of them is cut. `domain/first_line.rs` reads a document's
first line with words. `crates/nessa-artifacts-core/` decides what a write, a link and a
chat's deletion do, and whether that line or the name is the title, with no I/O
and Kani proofs. The rules are in the [artifact store feature](../../design/features/gateway/artifact-store.md).

Which tools show beside a chat, and what an agent suggested for a project
([tools](../../design/features/gateway/project-tools.md)), is the person's own.
`crates/nessa-conversation-core/src/project_tools.rs` names the tools and their ways,
`crates/nessa-conversation/src/application/service/creating/tools.rs` decides, and
`channels/tools.rs` in `crates/nessa-conversation-stores/` keeps them. A built-in server asks it in
`offered` for the tools of one chat, and again when a tool is called.

A project's databases ([databases](../../design/features/gateway/project-databases.md)) are read by a
program of its own. `crates/nessa-databases-core/` reads an address and writes what is asked as
SQL, with no I/O. `crates/nessa-databases-talk/` is what the gateway and the program say to each
other, and the limits both keep. `crates/nessa-databases/` is the program: one question, one answer, and it ends.
`crates/nessa-gateway-databases/` answers the `databases.*` calls and gives agents the built-in
`nessa-databases` tools. It starts the program through `nessa-gateway-readers`, five at most, and keeps the
record. `nessa-server/src/composition/project_tools.rs` wires it, together with services.

A project's HTTP requests ([requests](../../design/features/gateway/project-requests.md)) are read the
same way. `crates/nessa-apis-core/` says what the text of a `.http` file means, with no I/O.
`crates/nessa-apis-talk/` is what the gateway and the program say to each other, and
`crates/nessa-apis/` is the program. `crates/nessa-gateway-apis/` answers the `apiRequests.*` calls.
What both programs need is in `crates/nessa-folder-reader/`: the end of their own, and the way through
a folder. `crates/nessa-gateway-readers/` is the gateway's side: it runs such a program and
gives it the folder of a chat. A request is sent by `crates/nessa-local-pages/`.

A chat's services ([services](../../design/features/gateway/running-services.md)) are
servers its agent starts. `crates/nessa-services-core/` decides each step, with no I/O and
Kani proofs. `crates/nessa-services/` runs one task for each service and owns the ports
`Keeper`, `ServiceStore`, `Ports`, `Logs` and `Places`. `crates/nessa-services-host/` keeps the
programs through Shepherd, the rows and the record in `services.sqlite3`, and the logs.
`crates/nessa-gateway-services/` answers the `services.*` calls and gives agents the built-in
`nessa-services` tools.
`nessa-server/src/composition/project_tools.rs` wires all of it, and `nessa-gateway-services` ends the services of a chat that is gone.
`nessa-conversation` knows only its port `ChatServices`: what to show beside a chat,
whether its services stay still while it moves, and that a chat left or goes.

Servers that something else started in a chat's folder
([found servers](../../design/features/gateway/found-servers.md)) are looked for by a program
that looks once, started through `nessa-gateway-readers`. `crates/nessa-found-servers-talk/`
is what the two say to each other. `crates/nessa-found-servers/` is the program: `mine.rs`
decides which listeners count, with no I/O, and the modules in `platform` ask the system.
`found.rs` in `nessa-gateway-services` answers `services.listFound`, with the list of
[nessa-ports](https://github.com/nessalabs/nessa-ports) for the order of looks that overlap.

The timers an agent shows in a chat ([views](../../design/features/agents/chat-views.md),
[a timer's states](../state/services/gateway/view-timer.md)) are records of their own.
`crates/nessa-view-timers/` decides what a press or the time does to one and keeps
the time through the ports `TimerStore` and `Alarms`.
`crates/nessa-view-timers-store/` keeps them, and who changed what, in
`view-timers.sqlite3`. `crates/nessa-alarms/` is the one wall clock with alarms, which
the workflows use too. The chat service starts, joins and erases a chat's timers in
`sending/view_timers.rs`.

A person's bookmarks ([bookmarks](../../design/features/gateway/bookmarks.md)) are
one tree of folders and pages. `crates/nessa-bookmarks-core/` decides where a step
may land, with no I/O and Kani proofs. `crates/nessa-bookmarks/` says what a name
and an address may be, makes a list of steps whole or not at all, and owns the
ports `BookmarkStore` and `BookmarkPolicyEvaluator`. `crates/nessa-bookmarks-store/`
keeps the tree, its revision and the record of changes in `bookmarks.sqlite3`, and
its `src/cedar/` holds the policy for who may use them. `nessa-gateway-desk/src/bookmarks.rs`
answers `bookmarks.list`, `bookmarks.change` and `bookmarks.follow`, and
`nessa-server/src/composition/bookmark_tools.rs` gives agents the same steps as the
built-in `nessa-bookmarks` tools.

The chats a person set aside ([reminders](../../design/features/gateway/reminders.md))
are one fact for a person and a chat: until a time, or with none.
`crates/nessa-reminders-core/` decides what an ask does to it, with no I/O and Kani
proofs. `crates/nessa-reminders/` owns the ports and says who asked and why.
`crates/nessa-reminders-store/` keeps them, and the record of changes, in
`reminders.sqlite3`, with the policy for who may use them in `src/cedar/`.
`nessa-gateway-desk/src/reminders.rs` answers `reminders.list`, `reminders.follow`,
`reminders.set` and `reminders.delete`. `nessa-gateway-sessions/src/set_aside.rs` is
the port that tells of an accepted message, and
`nessa-server/src/composition/reminders.rs` clears the reminder then, and every
reminder of a chat whose deletion is recorded. The window's
side is `src/desktop/reminders/`, whose clock says what is due, and
`src/desktop/issues/ui/set-aside.tsx`, the menus and the card
([reminders in the window](../../design/features/desktop/chat-reminders.md)).

A person's saved agents and skills ([definitions](../../design/features/gateway/definitions.md)).
`crates/nessa-definitions-core/` decides which version is newest and in use, with no
I/O and Kani proofs. `crates/nessa-definitions/` says what an `AGENT.md` and a
`SKILL.md` may hold, turns an agent into Claude's or Codex's file and back
(`src/domain/convert/vendors/`, one file for each tool), and owns the ports `DefinitionStore`
and `DefinitionPolicyEvaluator`. `crates/nessa-definitions-store/` keeps every version
and the record of changes in `definitions.sqlite3`, and its `src/cedar/` holds the
policy for who may use them. `crates/nessa-definitions-folders/` is the adapter of the port
`Elsewhere`: it reads what lies in Claude's, Codex's and the shared folder and keeps
nothing. `crates/nessa-gateway-definitions/` answers `definitions.*`,
and `nessa-server/src/composition/chat_tools.rs` opens the store and says where those folders are.

A chat can start with saved versions. `nessa-conversation/src/application/saved_start.rs`
has the port `SavedStarts`, and `crates/nessa-chat-definitions/src/saved_starts.rs` answers it
from `nessa-definitions`. The exact versions are kept with the chat's pinned start.
`skill_tools.rs` beside it is the built-in `nessa-skills` server with `load_skill`, given
only to chats with skills, and `turn_numbers.rs` reads the spans of such a chat's turns
and keeps one row for each in `definitions.sqlite3`.

An app's records ([plugin records](../../design/features/gateway/plugin-records.md))
follow the same layers: `nessa-apps-core/src/record.rs` decides revisions, limits
and cursors, `nessa-app-package/src/domain/record.rs` holds keys and values,
`infrastructure/record_json.rs` checks that a value is JSON, and
`infrastructure/record_store.rs` keeps them in the installed-app database.
`nessa-installed-apps/src/records.rs` is the use case, `record_changes.rs` beside it wakes
who follows them,
`nessa-gateway-work/src/records.rs` the page's methods, and
`nessa-server/src/composition/record_tools.rs` the built-in `nessa-records` tools
an agent in the app's chats uses. Packages built in other repositories and shipped
with Nessa are in `nessa-app-package/shipped/`.

`crates/nessa-attachments/` (crate `nessa-attachments`) owns the files a
conversation uploads so its messages can refer to them. The HTTP upload route
(`http.rs`) and the adapters that meet the conversation context
(`conversation.rs`) stay in `crates/nessa-gateway/src/attachments/`. `domain/value_objects/` describe a file
(`Attachment`: digest, `MediaType`, size, which must all agree), the verified
`Caller` behind an action, and one `UploadTicket` with its five-minute
`TicketLifetime`; `domain/entities/` owns the `Hold`, one conversation keeping
one stored file and remembering the file that was uploaded to produce it;
`domain/aggregates/` owns the `TicketBook`, where single use, expiry, replacement
by the same request made again, withdrawal, and the bounds on outstanding
tickets (in all, per organization, per conversation) are decided together. `application/` owns
`AttachmentService` and its ports: `AttachmentStore` and `StagedUpload` for
bytes, `AttachmentAudit` for evidence, `ImageNormalizer` for turning an uploaded
image into the one that is kept, `ConversationOwnership` for asking who owns a
conversation without opening an agent, `TicketSecrets` for randomness, and
`UploadBody` for a transfer however it arrives. `infrastructure/store.rs` keeps
bytes once per digest under `attachments/blobs/` and one record per hold under
`attachments/holds/<sha256(organization)>/<conversation>/`, private, with every
name derived rather than copied from input and one lock ordering every change.
Holds live until their conversation is closed or deleted, and a hold written
for a conversation deleted while its bytes were still arriving is taken back;
`audit.rs` commits one private record per transition; `conversation.rs` and
`images.rs` implement the conversation context's `ConversationAttachments` and
the SDK's `UserImageSource` on top of this context. `entrypoint/http.rs` is
`PUT /attachments` and its preflight: it authenticates nobody, acts only on a
ticket the authenticated socket issued, streams the body, and answers with the
stored reference. `crates/nessa-gateway-sessions/src/attachments` answers
`attachments.beginUpload` and `attachments.writeUpload`.
`product/file_access.rs` reads a held file for `artifacts.read`, which
`nessa-gateway-work/src/artifacts/files.rs` answers.
Composition builds the store once in `composition/attachments.rs` and hands out
the service (shared by the socket and the route through a narrow `FromRef`), the
conversation port, and the image source; it is composed only when an agent is.
The normalizer is an argument of that factory: `infrastructure/normalizer.rs`
fits every upload that says it is an image to the selected model's `imageInput`
limits from the SDK catalog, through `crates/nessa-images`, reading the encoding
from the bytes and never from the declared type. Composition also hands it the
running system's image decoder, which is the one thing here that reads outside
this process, so a test can put a decoder that refuses, answers nonsense, or
stops dead in its place. A model with no recorded limits has no image prepared
for it, and `ImageNormalizer::offers_images` says so before a ticket is issued:
an `image/*` `attachments.beginUpload` on such a gateway is refused with
`image_input_unsupported` rather than answered with a ticket for bytes no
message could name.

`domain/value_objects/artifact_id.rs` derives an immutable held-registration
identity from its saved minted generation. `application/artifacts.rs` owns the
local `AttachmentArtifacts` facts/range/drain port and immutable range/byte types.
`domain/entities/hold.rs` publishes `RetiredFrom`, the Pending/Held predecessor
consumed by successful discard outcomes, reversal audit and saved retirement.
`infrastructure/hold_record.rs` owns the typed Pending/Kept/Retired saved codec;
`store/artifacts.rs` scans exact identities incrementally and archives retirement
metadata. `store/source.rs` consumes `nessa_local_storage::read_workers` with one shared,
nonwaiting manifest/range slot. The source is local and not composed into protected
transport or gateway shutdown. State order and remaining activation boundaries
are owned by [artifact sync](../design/artifact-sync.md).
`src-tauri/src/attachments/` is the desktop half: the file a person picks, as
a path rather than as bytes. `FilePicker` is the operating system's own dialog,
`ChosenFiles` is the filesystem — a chosen file's kind, length and bytes —
`ContentTypes` is the platform's own type database, `AttachmentTickets` is
the desk the one-shot tickets are minted at and spent, `DragBoard` is the drag
pasteboard, and `Readiness` is the chooser that decides who can fetch a file
that is not on this disk yet. Separate ports, because they are separate outside
things: a dialog needs a window server, a disk answers about a path, a type
database is Launch Services or shared-mime-info answering about a format, a
ticket needs the operating system's randomness to mint and its clock to expire,
a pasteboard belongs to a drag session and is gone when that session is, and a
cloud service answers about a placeholder on its own schedule. The length and the contents stay together because they are the
same disk answering at the same moment, and only one double can stage a file
that turns out longer than it claimed. The ticket desk is a port for the same
reason and one more: it is where the rule that a page cannot name a path lives,
so a substitute has to be able to stage the two refusals no real desk can be
made to produce on demand — a ticket presented twice, and one presented too
late. All of them are built in `composition.rs` and injected.

The content type is what keeps the product rule honest. A dropped file is typed
by the platform through the browser; a picked one had nothing to type it, so it
was classified from a 24-entry extension table and every format the platform
knew and the table lacked — `.ico`, `.jpe`, `.svgz`, `.jp2`, `.xbm`, `.tga`,
`.dib` — uploaded when dropped and travelled as a path when picked. Now both
routes ask the platform first and fall back to the table, which is one call with
one set of inputs. macOS is untested and Linux has never been run; that is
stated in the module header too.

Dropping is the host's too, for one reason: `dragDropEnabled: true` is the only
way a dropped file's path can be known, and turning it on costs the webview
*every* HTML5 drag event rather than only the ones carrying files — wry's
listener returns `true` and the drop never reaches the DOM. So the page receives
no drag or drop events at all in the app, and `attachments/dropping.rs` supplies
what it lost: dropped files go through the same `describe_each` a picker
selection goes through, dragged text and web-page images are read off the drag
pasteboard (`attachments/dragged.rs`, snapshotted on `Enter`, because the
session's payload is gone by the time a drop event reaches a handler), a dropped
folder is walked here under `MOST_FOLDER_FILES` and `MOST_FOLDER_ENTRIES`
instead of by the page, and a `dragging` event tells the panel when to draw the
drop target.

Both gestures name themselves through `Announce::began`. A drop receives a
host-minted `Batch` when it lands; a `+` selection receives a `Batch` that wraps
the panel's validated picker request ID, registered before the command starts.
That identity travels through the picked event and every readiness event, so
overlapping picker calls need no invocation or delivery order assumption.
Unknown and retired batch names have no destination and are ignored instead of
falling back to the active tab. The
[attachment gesture design](../design/attachment-gestures.md) records the panel's
destination ownership and race table.

A **drop** gives one of three answers, and two of them land on a draft: the
files and the refusal. Both travel back on the `Dropped` with the name attached,
and the panel routes both by it. The third is dragged text, which goes to the
focused composer and names no draft — so a drag carrying no paths is never
announced, and the name it is given anyway is never looked up. That is
`attach_begun_by`, and it is a rule with a test rather than a condition inside a
function that needs a window.

A **`+`** captures the whole destination at the gesture boundary: the Redux
store, conversation ID, resource manager, and attach command. It registers a
picker request ID before invoking the host and uses the captured destination
for the returned files. Readiness events use that same request ID to find their
captured destination, even if another picker started or settled in between.
`gesture: "picked"` remains part of the event contract; its seam is in
`readiness.rs`.

The name exists because an attach can be three quarters of a minute behind its
gesture, and by then the open tab is no evidence of anything. Picker readiness,
returned files, refusals, and drops keep the destination captured for their
gesture; an older completion cannot clear a newer pending operation. A drag of
text is deliberately not named: it pastes into the focused composer and never
looks a name up.

`attachments/readiness.rs` is the seam for a file that is not readable yet. A
file iCloud is keeping answers a `stat` with a real name, type and length and
has nothing behind it, and a path handed over for one of those is a path the
agent fails to open some minutes later with nothing on screen to explain it.
Handlers claim a file by asking the operating system what it is keeping — the
dispatch is on the file's *state*, never on its type, since the type already
decides the route and must go on deciding only that — and each owes a bound, a
typed outcome, and no history: once the bytes are here it is an ordinary local
file. There is an iCloud handler and a refusal; other File Provider extensions
are dataless in the same way and are not handled, because whether they
materialise on read is theirs to decide and nothing here can find out. While a
file is being readied the panel shows a named tile that does not claim the file
is attached and holds the send, and it goes on any outcome.

Nothing that is not a regular file is opened, and both the look and the read
carry deadlines on plain threads rather than the blocking pool, so a FIFO or a
stalled mount costs one thread instead of wedging the panel for the session. A
read is authorised by a one-shot ticket the picker minted, not by a path the
page names.
`attachment` and `attachment_bytes` are the whole rule and are pure: an absolute
path with its final component and its length, or bytes within the bound, or a
typed `NotAttached` refusal. A path that is not valid UTF-8 is refused rather
than lossily renamed, a file past `LARGEST_ATTACHMENT_BYTES` is refused before
it is allocated, and one unusable file refuses the whole selection instead of
shortening it silently; cancelling is an empty answer, not a failure. The page
calls `choose_attachment_files` and, with the ticket it answered with,
`read_attachment_bytes` through `src/host/window.ts`, and the host calls the dialog plugin, so
`src-tauri/capabilities/` stays as it was — the same arrangement as
`install_update`.

The reading exists because the file's type decides its route and the gesture
never does. An image is uploaded and normalised however it was attached, so the
images among a picker's answers are read back before they are staged, while
everything else travels as the path alone. `src/conversation/model/attachments.ts`
owns that decision in `declaredMediaType`, which for a file nobody opened has
only the name to go on.

Holds live until their conversation closes; what expires on its own is an unused
ticket. Tests under `tests/attachments/` split domain rules, the service over
doubles, the real store on a real filesystem, audit records, the adapters, the
HTTP boundary, the wire mapping, the socket and router, and the facts this
context and the published protocol schema must agree on (`agreement.rs`).

## Background tasks

`composition/background_tools.rs` exposes source-bound start, status and cancel
through the existing MCP relay. `conversation/application/service/sending/background_tasks.rs`
coordinates admission, native-call binding, detached execution and internal
continuation. Its runner, store and argument-decoder ports live in
`conversation/application/background_tasks`; immutable lifecycle transitions live
in `conversation/domain/background_task`. `infrastructure/background_tasks`
implements transactional current-state/audit persistence, the local Shepherd
adapter. The service decorates existing tool rows; frontend transcript code
retains their background identity while the turn ends. Every task runs on this
gateway's own machine ([ADR 1417](../adr/todo/1417-gateways-everywhere.md)).
See [the lifecycle](../state/services/gateway/background-tasks.md).

## Live documents

People and agents edit one Markdown document at once through
[`nessa-docs`](../../crates/nessa-docs/src/lib.rs). Its rules are
[live documents](../../design/features/gateway/live-docs.md); its charts are
[Edit a document together](../state/services/gateway/live-doc.md),
[Versions and agent edits of a live document](../state/services/gateway/live-doc-versions.md) and
[Save a whole document into a live one](../state/services/gateway/live-doc-whole.md).

| Where | What it owns |
| --- | --- |
| `crates/nessa-docs-core` | With no I/O: the versions a document owes, where an edit's words are, when a version is due, and the limits |
| `crates/nessa-docs/src/application/session.rs` | One open document: its versions and agent edits, over the sync engine's `LogSession`, which is the only writer of its change log |
| `crates/nessa-docs/src/application/host.rs` | What the engine needs from here: `DocLog` and `DocAccess` as its store and its access, and what a write says about versions |
| `crates/nessa-docs/src/application/merge.rs` | `DocMerge` as the engine's merge |
| `crates/nessa-docs/src/application/service.rs` | Which documents are open, making owed versions, tending each document on its own, and which ones to look at again |
| `crates/nessa-docs/src/application/ports.rs` | `DocLog`, `DocVersions`, `DocAccess`, `DocMerge` and `DocClock` |
| `crates/nessa-docs/src/infrastructure` | The SQL change log, versions in the artifact store, the one text of a document in the engine's Yrs merge, and the wall clock |
| `crates/nessa-docs/src/stand_ins` | An in-memory version of every port, with faults a test can order |
| `crates/nessa-docs/src/application/tending.rs` | What runs beside open documents: recovery at start, and the tick |
| `crates/nessa-chat-artifacts/src/live_documents.rs` | What a chat saves into a Markdown document: the caller's words for `LiveDocs::save`, and its refusals in the chat's. It also tells the chats that show a document of each new version |
| `crates/nessa-gateway-cloud/src/live_docs` | One connection's open documents: their live ids, the parts of their state, and the events it is sent. `access.rs` asks the access policy about the artifact's owner |
| `crates/nessa-server/src/composition/live_docs.rs` | Opens the change log and builds `LiveDocs` on the gateway's artifact store |
| `crates/nessa-gateway-cloud/src/methods/docs` | The `docs.*` methods over that. `seat.rs` is what is kept for one connection |

```text
methods::docs ──▶ live_docs::DocDesk, ConversationService (edit_artifact, publish_file, artifacts.addVersion)
       │ call
       ▼
application::LiveDocs ──one for each open document──▶ application::session
       │ asks                                              │ decides with
       ▼                                                   ▼
application::ports                                    nessa-docs-core, nessa_sync::shared_log
  DocLog       ◀── infrastructure::SqlDocLog, stand_ins::MemoryDocLog
  DocVersions  ◀── infrastructure::ArtifactVersions, stand_ins::MemoryVersions
  DocAccess    ◀── nessa-gateway live_docs::ArtifactAccess, stand_ins::MemoryAccess
  DocClock     ◀── infrastructure::WallClock, stand_ins::ManualClock
```

A session ends when its document is deleted, when a save does not come back
as saved, or when nobody is left; the next caller opens another.

`crates/nessa-docs/tests/fixtures/yjs-edits.txt` is what
`node yjs-edits.mjs 12` in that folder prints with `yjs` 13.6 installed: runs
of two real Yjs windows, each update in hex, then `=` and the text both end
with, then `+` and the whole document.

Versions stay with the artifact store and access with its policy; this crate
only asks for them. A gateway that does not open the artifact store, as on a
shared deployment, builds no `LiveDocs`, and `docs.*` answers
`not_supported`.

## Documents shared with people outside

[`nessa-shared-docs`](../../crates/nessa-shared-docs/src/lib.rs) carries a live
document's edits to the page's room in Nessa Cloud and back, and moves the
content when who can open a page changes. Its rules are [shared documents](../../design/features/gateway/shared-docs.md); its
charts are [carrying edits](../state/services/gateway/shared-doc.md) and
[switching](../state/services/gateway/shared-doc-switch.md).

| Where | What it owns |
| --- | --- |
| `crates/nessa-shared-docs-core` | With no I/O: the next step of a switch, whose key to give or take back, and how long to wait |
| `crates/nessa-shared-docs/src/application/shared_docs.rs` | One carrier for each shared page: starting, stopping, settling after a switch |
| `crates/nessa-shared-docs/src/application/carrier.rs` | One connection to a room: joining and everything it hears |
| `crates/nessa-shared-docs/src/application/send.rs` | What goes to the room: changes, saved copies, replacements, cursors |
| `crates/nessa-shared-docs/src/application/desk.rs` | The owner's seat in the live document, and how a document's room is filled after a switch |
| `crates/nessa-shared-docs/src/application/page_side.rs` | What a document and an app do alike as the page's owner: the next step of a switch, reading and putting content |
| `crates/nessa-shared-docs/src/application/app_mover.rs` | An app's page: reading the room before a switch and filling the new one |
| `crates/nessa-shared-docs/src/infrastructure/app_moving.rs` | Running the app script's `movedCopy`, copied in `app-script/`, in QuickJS with limits |
| `crates/nessa-shared-docs/src/application/follower.rs` | Follows the gateway's record of shared pages |
| `crates/nessa-shared-docs/src/domain` | What each refusal and end asks for |
| `crates/nessa-shared-docs/src/infrastructure` | The live service over HTTP and a socket |
| `crates/nessa-shared-docs/src/stand_ins` | The live service and the other ports in memory, with faults a test can order |
| `crates/nessa-gateway-cloud/src/nessa_cloud/shared_docs` | Which pages are followed, read from the publishing ledger and the artifact store, and settling one for publishing |
| `crates/nessa-server/src/composition/shared_docs.rs` | Starting it, once the live documents and the ledger are there |
