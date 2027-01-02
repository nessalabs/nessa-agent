# Product method classification: source catalogue and implementation plan

Owner: [#921](https://github.com/nessalabs/nessa-agent/issues/921). This is the
implementation companion to [ADR 921](../adr/todo/921-close-product-method-classification.md).
The ADR owns the architectural decision; this document owns the source inventory,
type sketch, migration and regression plan.

Status: the identity slice and the lane and capacity part of the cutover are
implemented. The generator emits `ProductMethod` (with `as_str`, `parse`,
`grant`, `lane` and whether it `takes` given params) and `ProductLane`; each manifest
method declares its `lane`, which selects both the socket's response lane and
the gateway pool in `product/admission.rs` (`Admission`); the top-level
handler route is an exhaustive match on `ProductMethod`, and a request passes
`Request`, `Admitted` and `Authorized` on its way to it. A method that moved to an
area goes from `Admitted` through [the one way in](../../design/features/gateway/gateway-call.md) instead. Still string-based, and
still proposed below: the admission plan (`paired_action`, the own-check list,
paired-share actions), handler modules' own exact-name cases, and the synthetic
extension compile probe. The catalogue below is the snapshot the design was
reviewed against.

## Current source catalogue


The manifest already owns product method names, parameter types, and the Cedar
grant asked before dispatch. Its generator publishes string constants,
`PRODUCT_READY_METHODS`, and `action_for_method`. The gateway then makes four
independent choices from the original string:

1. `product/socket.rs` routes exact names and name prefixes to handler modules;
2. `ResponseClass::for_method` selects Control, App, Record, or the Ordinary
   default before work takes a lane permit;
3. the socket separately selects server execution capacity (controls, record
   reads, deletions, upload beginnings, artifact reads, or ordinary requests);
   App work has no socket-owned server permit, and connection-owned paths branch
   before these pools; and
4. `product/read_access.rs` selects Drive and Comment paired access from exact
   names, gives every other method of a person's own work the Write default, and separately
   lists methods whose own read/list/follow admission is authoritative. For
   Share/Unshare/Shares, `ChatGrantsArea` in `nessa-gateway-people` asks the paired
   check after manifest-grant admission.

Handler modules make further exact-name choices. Subscriptions have
connection-owned dispatch before the ordinary handler; the handshake and
`connection.get` have lifecycle-owned dispatch. Unknown strings are refused as
`not_supported`, but they currently inherit the Ordinary lane on their way to
that refusal, subject to existing request validation, session checks and lane
capacity. An invalid or saturated request can therefore be refused earlier.

The test then named `every_manifest_method_has_one_runtime_dispatch_path` (now
`manifest_methods_are_the_advertised_methods_and_have_grants`) proves only
that manifest names equal the generated advertised-name list and that most names
have a generated grant. A newly generated, granted name satisfies those checks
without selecting a handler, a non-default lane or execution pool, or paired admission. No
advertised method is presently known to lack a handler, and this finding was
source inspection rather than a runtime reproduction.

The extension path therefore crosses these owners:

| Concern | Current owner | Extension step |
| --- | --- | --- |
| Wire name, params, grant | `protocol/product/manifest.json` and `v1.json` | Add the method/schema and regenerate Rust and TypeScript |
| Known-name identity | generated string constants/list | Generated indirectly from the manifest |
| Authentication lifecycle | product socket | Place handshake and session methods in their lifecycle path |
| Handler route | product socket and handler module | Add a top-level route and the handler's exact method case |
| Response capacity | product socket | Add a lane case only when the Ordinary default is wrong |
| Execution capacity | product socket | Select a server pool; otherwise the ordinary-request pool is inherited |
| Paired admission shape | `product/read_access.rs`; `chat_grants/changing.rs` and `listing.rs` in `nessa-gateway-people` | Update the own-check list or Drive/Comment choice; the compound paired share action |
| Policy verdict | Cedar behind the access ports | Keep deciding whether the admitted principal may act |
| Client presentation | generated client plus the consuming feature | Add the typed call and its product behavior |

This is related to #797 only at a later boundary. A future private admitted
command may bind the parsed method, caller, and immutable initiation together.
That command must still check grant freshness at effect entry; issuance cannot
turn an authorization observation into a permanent capability. This decision
does not implement or enlarge that work.

Current source owners (reviewed at `9812c3c`):
[manifest](../../protocol/product/manifest.json),
[generator](../../scripts/generate-product-protocol.mjs),
[socket](../../crates/nessa-gateway/src/product/socket.rs),
[paired access](../../crates/nessa-gateway/src/product/read_access.rs),
[follows](../../crates/nessa-gateway/src/product/following/mod.rs), and
[writer tests](../../crates/nessa-gateway/tests/product/socket/writer.rs),
[artifact reader](../../crates/nessa-gateway/src/product/file_access.rs),
[record admission](../../crates/nessa-gateway/src/product/record_read/dispatch.rs), and
[catalogue admission](../../crates/nessa-gateway/src/product/catalogue_read/dispatch.rs).

## Proposed admission taxonomy

The fourth field is `AdmissionPlan`: it
selects an existing admission owner and the operation shape that owner consumes.
It is neither a policy verdict nor a universal authorization executor. Runtime
facts and policy evaluation stay inside those owners. The source catalogue below
assigns one path to each current manifest method; it inventories socket-level
admission, not downstream application policies inside a successful handler.

| Plan path | Existing owner and stages retained |
| --- | --- |
| Authentication | Socket challenge/authentication; authenticated repetition retains its refusal path |
| CurrentSession | Socket's `connection.get` path and browser presence |
| Manifest | `read_access::admit_request` asks the generated grant; no extra socket-level paired action for this method |
| Request(Drive / Comment / CatalogueWrite) | `read_access::admit_request` consumes this typed static shape; preserves owner fallback, paired facts and current pairing-grant substitution for Drive/Comment; Cedar decides the result |
| ManifestThenConversationRead | Request owner admits generated grant, then conversation handler calls `admit_conversation` |
| ManifestThenList | Request owner admits generated grant, then conversation handler calls `admit_list` |
| ManifestThenArtifactRead | Request owner admits generated grant, then attachment reader calls `admit_conversation` before artifact effects |
| PassiveRecord / PassiveCatalogue | Record/catalogue read facade constructs `AdmitPassiveRead`: generated passive grant, current identity/binding, metadata/grant and policy checks before source work |
| ManifestThenShare(Share / Unshare / Shares) | Request owner admits generated grant, then `ChatGrantsArea` asks paired-share admission with the typed action before effects; transactional share checks remain in application/storage |
| FollowConversation | The follow engine asks before and after each read: `admit_now`, then `admit_conversation`, which retains pairing-grant substitution |
| FollowList / FollowAgents | The follow engine asks before and after each read; the list's read calls `admit_list`, and agents follow asks its manifest grant |

The other fields select a handler entry point, response lane and execution
capacity. Capacity values name the existing Controls, RecordReads, Deletions,
UploadBegins, ArtifactReads and Requests pools. AppOwned retains capacity with
the conversation service after socket departure; ConnectionOwned branches before
these pools. Authentication retains pre-authentication ownership and the Requests
pool on an authenticated repetition. No new permit owner is introduced.

Static shape selection moves to the plan; existing admission facades consume it
instead of rematching strings. Request and share shapes do not copy Cedar rules.
Handler operation dispatch can retain exact typed matches, but must not invent a
second routing owner. Required plan fields have no defaults; the synthetic
extension probe checks catch-all inheritance. No compile-time claim covers a
future policy check that an implementation fails to model: semantic completeness
still needs source review and per-method tests against this catalogue.

Unknown strings stay on the current validation, authentication and bounded
Ordinary refusal path; early parsing does not bypass those checks. Classification
contains no cached verdict, membership, grant or policy revision. The future
admitted-command proposal in #797 remains outside this migration.

## Complete current method catalogue

Snapshot: all manifest methods at `9812c3c`; path labels refer to the owners above.
The cutover's tests should encode reviewed expectations, not derive expected
values from the new classifier under test. `Authentication` is phase-sensitive
as described above; unknown names are absent and retain Requests/Ordinary refusal.

| Method | Handler owner | Response lane | Execution capacity | Admission plan |
| --- | --- | --- | --- | --- |
| `connection.authenticate` | `socket` | Ordinary | Authentication | Authentication |
| `connection.get` | `socket` | Ordinary | Requests | CurrentSession |
| `gateway.getHealth` | `socket` | Ordinary | Requests | Manifest |
| `gateway.getReach` | `socket` | Ordinary | Requests | Manifest |
| `credentials.issue` | `socket` | Ordinary | Requests | Manifest |
| `credentials.issueForWindow` | `socket` | Ordinary | Requests | Manifest |
| `credentials.list` | `socket` | Ordinary | Requests | Manifest |
| `credentials.revoke` | `socket` | Ordinary | Requests | Manifest |
| `credentials.createLoginCode` | `socket` | Ordinary | Requests | Manifest |
| `sessions.create` | `conversation` | Ordinary | Requests | Request(CatalogueWrite) |
| `sessions.get` | `conversation` | Ordinary | Requests | ManifestThenConversationRead |
| `sessions.getRecordsHead` | `record_read` | Record | RecordReads | PassiveRecord |
| `sessions.listRecords` | `record_read` | Record | RecordReads | PassiveRecord |
| `sessions.list` | `conversation` | Ordinary | Requests | ManifestThenList |
| `sessions.listAll` | `conversation` | Ordinary | Requests | ManifestThenList |
| `sessions.send` | `conversation` | Ordinary | Requests | Request(Drive) |
| `sessions.steer` | `conversation` | Ordinary | Requests | Request(Drive) |
| `reviews.retry` | `conversation` | Ordinary | Requests | Request(CatalogueWrite) |
| `turns.remove` | `conversation` | Control | Controls | Request(CatalogueWrite) |
| `turns.stop` | `conversation` | Control | Controls | Request(Drive) |
| `sessions.getReceipt` | `conversation` | Ordinary | Requests | Request(Drive) |
| `sessions.addNote` | `conversation` | Ordinary | Requests | Request(Comment) |
| `sessions.getNote` | `conversation` | Ordinary | Requests | Request(Comment) |
| `reviews.answer` | `conversation` | Control | Controls | Request(Drive) |
| `questions.answer` | `conversation` | Control | Controls | Request(Drive) |
| `reviews.cancel` | `conversation` | Control | Controls | Request(Drive) |
| `timers.press` | `conversation` | Control | Controls | Request(Drive) |
| `sessions.close` | `conversation` | Control | Controls | Request(CatalogueWrite) |
| `sessions.archive` | `conversation` | Control | Controls | Request(CatalogueWrite) |
| `sessions.unarchive` | `conversation` | Control | Controls | Request(CatalogueWrite) |
| `sessions.setCompanion` | `conversation` | Control | Controls | Request(CatalogueWrite) |
| `sessions.removeCompanion` | `conversation` | Control | Controls | Request(CatalogueWrite) |
| `sessions.rename` | `conversation` | Control | Controls | Request(CatalogueWrite) |
| `sessions.listDecisions` | `conversation` | Ordinary | Requests | Request(CatalogueWrite) |
| `decisions.setAutoPick` | `conversation` | Ordinary | Requests | Request(CatalogueWrite) |
| `sessions.delete` | `conversation` | Ordinary | Deletions | Request(CatalogueWrite) |
| `sessions.reorderTurns` | `conversation` | Control | Controls | Request(CatalogueWrite) |
| `artifacts.read` | `nessa-gateway-work` `artifacts/files.rs` | Ordinary | ArtifactReads | ManifestThenArtifactRead |
| `attachments.beginUpload` | `nessa-gateway-sessions` `attachments` | Ordinary | UploadBegins | Request(CatalogueWrite) |
| `attachments.writeUpload` | `nessa-gateway-sessions` `attachments` | Ordinary | Requests | Manifest |
| `agents.list` | `socket` | Ordinary | Requests | Manifest |
| `agents.setNativeHooks` | `socket` | Ordinary | Requests | Manifest |
| `agents.follow` | `following` | Ordinary | ConnectionOwned | FollowAgents |
| `follows.stop` | `following` | Ordinary | ConnectionOwned | StopFollowing |
| `sessions.setApprovalMode` | `conversation` | Ordinary | Requests | Request(CatalogueWrite) |
| `sessions.setAgent` | `conversation` | Ordinary | Requests | Request(CatalogueWrite) |
| `sessions.fork` | `conversation` | Ordinary | Requests | Request(CatalogueWrite), then Act on the source (its owner only) |
| `agents.listRuntimes` | `agent_runtime` | Ordinary | Requests | Manifest |
| `agents.checkRuntimes` | `agent_runtime` | Ordinary | Requests | Manifest |
| `agents.setExecutablePath` | `agent_runtime` | Ordinary | Requests | Manifest |
| `agents.updateRuntimes` | `agent_runtime` | Ordinary | Requests | Manifest |
| `sessions.getCatalogHead` | `catalogue_read` | Record | RecordReads | PassiveCatalogue |
| `sessions.listCatalog` | `catalogue_read` | Record | RecordReads | PassiveCatalogue |
| `sessions.getCatalogEntry` | `catalogue_read` | Record | RecordReads | PassiveCatalogue |
| `mcpApps.callTool` | `mcp_apps` | App | AppOwned | Request(CatalogueWrite) |
| `mcpApps.getResource` | `mcp_apps` | App | AppOwned | Request(CatalogueWrite) |
| `mcpApps.release` | `mcp_apps` | Control | Controls | Request(CatalogueWrite) |
| `mcpApps.sendMessage` | `mcp_apps` | App | AppOwned | Request(CatalogueWrite) |
| `mcpApps.setModelContext` | `mcp_apps` | App | AppOwned | Request(CatalogueWrite) |
| `mcpServers.list` | `mcp_servers` | Ordinary | Requests | Manifest |
| `mcpServers.save` | `mcp_servers` | Ordinary | Requests | Manifest |
| `mcpServers.delete` | `mcp_servers` | Ordinary | Requests | Manifest |
| `mcpServers.check` | `mcp_servers` | Ordinary | Requests | Manifest |
| `mcpServers.authorize` | `mcp_servers` | Ordinary | Requests | Manifest |
| `mcpServers.revoke` | `mcp_servers` | Ordinary | Requests | Manifest |
| `pairings.create` | `pairing` | Ordinary | Requests | Manifest |
| `pairings.list` | `pairing` | Ordinary | Requests | Manifest |
| `pairings.get` | `pairing` | Ordinary | Requests | Manifest |
| `pairings.approve` | `pairing` | Ordinary | Requests | Manifest |
| `pairings.deny` | `pairing` | Control | Controls | Manifest |
| `pairings.cancel` | `pairing` | Control | Controls | Manifest |
| `pairings.setLinking` | `pairing` | Ordinary | Requests | Manifest |
| `pairings.setTunnel` | `pairing` | Ordinary | Requests | Manifest |
| `pairings.getTunnel` | `pairing` | Ordinary | Requests | Manifest |
| `pairings.getAccountDevices` | `pairing` | Ordinary | Requests | Manifest |
| `pairings.setAccountDevices` | `pairing` | Ordinary | Requests | Manifest |
| `github.getStatus` | `github` | Ordinary | Requests | Manifest |
| `github.connect` | `github` | Ordinary | Requests | Manifest |
| `github.cancelConnect` | `github` | Ordinary | Requests | Manifest |
| `github.disconnect` | `github` | Ordinary | Requests | Manifest |
| `peerGateways.add` | `peers` | Ordinary | Requests | Manifest |
| `peerGateways.list` | `peers` | Ordinary | Requests | Manifest |
| `peerGateways.remove` | `peers` | Ordinary | Requests | Manifest |
| `peerGateways.setRelay` | `peers` | Ordinary | Requests | Manifest |
| `peerGateways.setCopied` | `peers` | Ordinary | Requests | Manifest |
| `remoteGateways.list` | `remote` | Ordinary | Requests | Manifest |
| `remoteGateways.add` | `remote` | Ordinary | Requests | Manifest |
| `remoteGateways.remove` | `remote` | Ordinary | Requests | Manifest |
| `remoteGateways.getCredential` | `remote` | Ordinary | Requests | Manifest |
| `projects.create` | `channel` | Ordinary | Requests | Request(CatalogueWrite) |
| `projects.list` | `channel` | Ordinary | Requests | Request(CatalogueWrite) |
| `projects.setHome` | `channel` | Ordinary | Requests | Request(CatalogueWrite) |
| `boxes.ensure` | `cloud_boxes` | Ordinary | Requests | Manifest |
| `grants.follow` | `following` | Ordinary | ConnectionOwned | FollowGrants |
| `boxes.remove` | `cloud_boxes` | Ordinary | Requests | Manifest |
| `sessions.followView` | `following` | Ordinary | ConnectionOwned | FollowConversation |
| `sessions.follow` | `following` | Ordinary | ConnectionOwned | FollowConversation |
| `sessions.followList` | `following` | Ordinary | ConnectionOwned | FollowList |
| `grants.set` | `nessa_gateway_people::ChatGrantsArea` | Ordinary | Requests | ManifestThenShare(Share) |
| `grants.revoke` | `nessa_gateway_people::ChatGrantsArea` | Ordinary | Requests | ManifestThenShare(Unshare) |
| `grants.list` | `nessa_gateway_people::ChatGrantsArea` | Ordinary | Requests | ManifestThenShare(Shares) |
| `permissionRules.list` | `conversation` | Ordinary | Requests | Request(CatalogueWrite) |
| `permissionRules.revoke` | `conversation` | Ordinary | Requests | Request(CatalogueWrite) |

Catalogue membership checked against all **74** current manifest methods.

## Verification plan

| Change or defect | Enforcement |
| --- | --- |
| Manifest method has no unique Rust identity | Generator collision/coverage test fails; generated-output drift check fails |
| Generated `ProductMethod` gains a variant with no method plan | Rust compilation fails on the non-exhaustive match |
| A method arm omits handler, lane, execution capacity, or admission plan | Required `MethodPlan` fields make that arm fail Rust compilation |
| A new method silently inherits a catch-all plan | The synthetic extension compile probe fails if the unedited classifier compiles |
| Existing method is assigned the wrong handler/lane/capacity/admission plan | Table-driven gateway tests compare the plan with reviewed expectations |
| A selected handler does not implement its assigned method | Per-method handler tests reject `not_supported`; classification compilation alone cannot detect this |
| Generated names/actions disagree with the manifest | Generator tests and the renamed membership/action test fail |
| Unknown input becomes known or bypasses refusal | Socket test fails before handler effects and asserts `not_supported` after successful existing admission prerequisites |
| Control work can be starved by ordinary saturation | Existing saturated-lane socket tests fail; the migration adds one typed-method counterpart |

The implementation proof adds a generator fixture with a synthetic granted
method, regenerates into a temporary tree, and compiles the real gateway
classifier module without editing it. The expected result is a
non-exhaustive-match compiler error. This proves omission detection for a new identity: it cannot inherit an
existing plan. Required struct fields separately check completeness of the
plan. It does not prove correct assignments or handler invocation. After a
deliberate plan is added, focused tests assert its exact handler, lane, capacity,
and admission plan. The fixture must not modify checked-in generated files or the live manifest. Keep
the classifier dependency-light enough to compile that real module with
`rustc` in the temporary fixture; do not compile a retyped example classifier.
This probe belongs in the existing product-protocol check. No additional source
parser or AST-shape guard is needed to restate the compiler's check.

Rename `every_manifest_method_has_one_runtime_dispatch_path` to describe its
actual guarantee: manifest/generated method membership and generated action
membership agree. The exhaustive `ProductMethod -> MethodPlan` compilation
proof establishes classification completeness. Classification tests establish
the selected plan;
per-method handler tests establish implementation, and socket tests establish
that admission and execution consume the selected plan.

## Migration and ordering plan

| Slice | Change | Behavior proof |
| --- | --- | --- |
| Identity | Teach the generator to emit `ProductMethod`, `as_str`, and fallible parsing, preserving current wire strings. This inert publication replaces no running classifier | Generator round trips each manifest name and refuses unknown/case-changed names and variant collisions |
| Gateway cutover | Add the exhaustive `MethodPlan` and switch socket admission, queue/lane and execution-pool classification, lifecycle routing and handler entry points to the parsed identity in the same PR. Delete `ResponseClass::for_method`, `paired_action`, the own-check string list, execution-pool string checks, paired-share action string checks and prefix routing as their consumers move; no merged intermediate state keeps two authorities | A reviewed per-method table checks handler/lane/capacity/admission plan; handler tests exercise each target; existing authorization, unknown-method, capacity and saturation suites pass |
| Extension proof (part of cutover) | Rename the overstated membership test and add the synthetic extension compile probe to the existing product-protocol check | A new manifest variant cannot compile against the unedited classifier; making a plan field optional/defaulted must be rejected in review and exercised by the classification tests |

The complete catalogue above supplies the cutover's expectations. Tests must
separately exercise response-slot and execution-pool saturation: an available
Deletions/UploadBegins/ArtifactReads execution pool does not bypass the Ordinary
response-slot bound, while full Requests execution capacity does not consume
those independent pools. AppOwned capacity remains with the conversation service
when a socket disappears.

The following ordering cases supply the cutover's socket regression matrix.
Each row needs a positive and refusal assertion where applicable; implementation
adds exact test names to the PR, rather than treating this design as executed proof.

| Input/order | Preserve at cutover | Evidence owner |
| --- | --- | --- |
| Authentication method before and after authentication | Existing challenge/authentication path; `already_authenticated` after authentication | Socket handshake tests |
| Valid known ordinary/app/record method | Its current handler, admission facts and lane; one parsed identity reaches execution | Per-method table, handler and socket tests |
| Unknown name, valid session and available Ordinary slot | `not_supported`, no handler effects | Socket unknown-method test |
| Unknown name with invalid frame, expired session or saturated Ordinary lane | Existing validation/authentication/capacity refusal ordering; no early parser response that bypasses it | Socket validation, expiry and saturation tests |
| Ordinary or App work held while a control arrives | Control admission and bounded response delivery keep their independent capacity | Existing writer/control saturation tests plus typed-method counterpart |
| Paired Drive, Comment, catalogue Write and own-check method | Same target, initiator and Cedar question before effects; unchanged policy verdict authority | Paired-access and socket tests |
| Record head/page or artifact read with manifest grant refused, then with grant admitted but conversation read refused | Either stage prevents source/handler effects; valid grant plus admitted read succeeds | Passive-read and artifact socket tests |
| Share/unshare/shares from a paired party, including a credential holding the manifest grant | Preserve both the manifest grant and the distinct paired Share/Unshare/Shares question before effects; refusing either stage prevents handler effects | Paired share admission and socket tests |
| Subscription starts, refreshes and ends | Existing connection ownership, per-batch authority checks and teardown | Subscription socket tests |

Each slice updates generated output and consumers together. There is one current
wire contract: no alias parser, legacy enum, dual dispatch, schema-version bump,
or compatibility path. The migration neither adds a command bus nor moves every
gateway concern into the protocol crate. The plan contains only identity-based
classification; current credential, grant and conversation facts remain with
their existing admission owners and are read at the same boundaries as today.

