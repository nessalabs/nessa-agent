# Codebase structure: Identity, pairing, and local vault

Back to [Codebase structure](../codebase-structure.md).

## Identity and access library

The auth pairing producer keeps invitation/consent values in `domain/pairing/`, orchestration and receiver/private-state ports in `application/pairing/`, and OPAQUE/TLS/private storage in `adapters/pairing/`; the local registry pairing module owns persistence and device proof verification. Its owning tests remain beside the adapters and domain fixtures under `tests/domain/pairing/`. Design: [device pairing](../design/auth/device-pairing.md); a peer gateway enrolls through the same flow under its own consent class and principal kind ([peer gateways](../design/auth/peer-gateways.md)). The immutable peer-only same-person choice belongs to those consent values. `domain/pairing/value_objects/person_link.rs` validates attribution against exact credential, enrollment and original revocation evidence; `application/pairing/person_links.rs` exposes the effect/source ports. The registry's `pairing/person_links.rs` supplies a coherent serialized cut, and `nessa-conversation-stores/src/infrastructure/store/person_links.rs` owns the separate grant-file link and audit transaction, restart repair and consumed-removal receipts. `store/grant_database.rs` owns the production `<namespace>/access-grants/access-grants.sqlite3` path and version/shape validation for live and read-only snapshot openers; `grants.sql` owns the current schema. Root binds cleanup independently of native listener and agent configuration. Focused regressions live in `tests/device_pairing/infrastructure/person_links.rs`, composed-process `tests/device_pairing/mounted/same_person.rs`, retained peer `tests/peer_gateways/same_person.rs`, `tests/conversation/grant_database.rs`, backup `tests/backup/deletion.rs` and auth `tests/domain/pairing/person_link.rs`.

The native server consumer is the `crates/nessa-device-pairing/` crate. `application/`
holds the owner use cases (`owner.rs`), approval through to an issued credential
(`activation.rs`), cleanup of ended stages (`cleanup.rs`), the receiver port
(`receivers.rs`) and the device status query (`read_status.rs`), whose
projection is `nessa_protocol::pairing::DevicePairingStatus`. What both ends of
a native connection run on is `crates/nessa-protocol/src/pairing/`: the pure
JSON codec (`wire/`), the length-prefixed frame reader both phases use
(`frames.rs`), enrollment framing (`enrollment_channel.rs`), the protected frame
bounds (`limits.rs`), and the deadline-and-wake socket with its shutdown
wake-ups and worker-fault mapping (`socket/`), which reads the monotonic
`nessa_protocol::clock::Clock`. `infrastructure/` holds the protected
product phase after an `openProduct` envelope (`protected.rs`), the gateway runtime
(`runtime.rs`, with the single code-registration worker in `registration.rs`),
connection workers (`connection.rs`), the listener, gateway identity
restore, `owner_commands.rs`, the owner-only handle the
product socket holds, and `owner_admission.rs`, the lease every owner command
holds until shutdown drains it. The crate's `tunnel/` is the public URL a
paired device reaches the gateway through. `alerts/` keeps which alerts a
paired phone asked for. `phone_alerts/` in `nessa-gateway-machines` answers its
calls and decides what a phone that is away is told of, and
`nessa-server/src/composition/phone_alerts/` reads what the phone may see and sends
through Nessa Cloud; [its rules](../../design/features/gateway/phone-alerts.md). The receiver port over the
conversation context's `LocalReceiverAuthority` is
`crates/nessa-server/src/composition/conversation_receivers.rs`, so the
conversation crate does not depend on enrollment. The native device client is
`crates/nessa-sync-client/src/pairing/client.rs`; the gateway links it for a
peer gateway's side, and gateway tests consume it.
The owner product methods are `nessa-gateway-machines/src/device_linking/`, the
`pairings.waitingChanged` forwarder loop (retry on a passing read failure, stop on
refusal or a closed connection) is `nessa-gateway/src/product/pairing_waiting.rs`, and the
product session over a protected native connection is
`nessa-gateway/src/product/native.rs`; mounting is
`nessa-server/src/composition/native_pairing.rs`, only when `config.json` names a
native listen address. Public tests are under
`nessa-server/tests/device_pairing/infrastructure/`, the owner routes in
`tests/device_pairing/owner_routes.rs`, activation and cleanup in
`tests/device_pairing/infrastructure/activation.rs` and the composed process in
`tests/device_pairing/mounted.rs` (with `product_client.rs`), all registered by
`tests/native_enrollment.rs`, which also registers the protected sessions in
`tests/device_pairing/infrastructure/protected.rs`; the protected connection's
write-wakeup unit test is the crate's `tests/protected_waker.rs`;
codec tests are `crates/nessa-protocol/tests/pairing/wire.rs`, the
frame reader's unit tests are `crates/nessa-protocol/tests/pairing/frames.rs`, the
socket stream's unit tests are `crates/nessa-protocol/tests/pairing/socket/deadline_stream.rs`
and owner admission's are the crate's `tests/owner_admission.rs`;
composition startup and shutdown tests are `tests/composition/native_pairing.rs`.
An account introduction (a phone of the signed-in Nessa Cloud account pairing
without a code) is `application/introduction.rs` (`IntroducePhone`, with the
`IntroductionVerifier` and `IntroductionAudit` ports) over auth's
`application/pairing/introductions.rs` and the registry's
`adapters/local/registry/pairing/introductions.rs`; `runtime.rs` binds it and owns
the introductions-changed generation that `product/socket/forwarding.rs` turns into
`pairings.waitingChanged`; `infrastructure/machine_name.rs` is the host name the
announcer and the Nessa Cloud directory share. Its tests are
`tests/device_pairing/infrastructure/introduction.rs` and the end-to-end
`tests/device_pairing/account_introduction.rs`
([ADR 2111](../adr/todo/2111-account-introduced-phone-pairing.md)).
Design: [device pairing](../design/auth/device-pairing.md#native-enrollment-consumer-b1),
[owner routes and mounting](../design/auth/device-pairing.md#owner-routes-and-mounting-slice-2a)
[activation and credential delivery](../design/auth/device-pairing.md#activation-and-credential-delivery-slice-2b)
and [protected reads](../design/auth/device-pairing.md#protected-reads-over-the-native-channel-slice-3).

The dialing side of a peer gateway is its own crate, `crates/nessa-peer-gateways/`.
`infrastructure/records.rs` keeps one private record per peer under
`peer-gateways/` and is the enrollment client's store for one enrollment
(`PeerSlot`), naming the gateway's own native key without copying it;
`infrastructure/commands.rs` holds the owner's enroll, list and forget, which
hand their evidence (`application/`, the `PeerAudit` port) to
`infrastructure/audit.rs`, one private file per record under
`peer-gateways-audit/`, and dial through the `PeerConnector` port, whose
TCP adapter is `infrastructure/connector.rs`. `infrastructure/poller.rs`
reads each kept peer's pinned status and what it granted, into a retained
cache beside its record, through `nessa-sync-client`'s public `retained`
module, up to `READS_AT_ONCE` peers at once. It scans the peer records
when they change and on the poll interval, not on every tick of a read in
flight. Each cycle holds that peer's
turn; `peerGateways.remove` and `peerGateways.setRelay` take that turn back by stopping that
peer's cycle. `peerGateways.add`, `peerGateways.remove`, and `peerGateways.setRelay` share the
record set, and a command that cannot take it does not stop a read.
Every change a cycle makes is audited through
`PeerCommands::poller_changed`. The
product methods are `nessa-gateway-machines/src/peers`, composed beside native
pairing in `composition/native_pairing.rs`, which starts and joins the poller.
Server tests are `tests/peer_gateways/enroll.rs` and the two-process case in
`tests/device_pairing/mounted.rs`, both registered by `tests/native_enrollment.rs`,
the two-gateway read in `tests/composition/peer_reading.rs`, and the
poller's cadence, the ended cause it keeps when a stop wins the status
wait, and the record of that cause, in the crate's `tests/poller.rs`.
Design: [peer gateways](../design/auth/peer-gateways.md#the-dialing-side),
[reading a peer](../design/auth/peer-gateways.md#reading-a-peer).

What a machine has (`MachineProbe`, its CPU, memory, disks and GPU) is read by
`nessa-gateway-machines/src/devices/infrastructure/machine.rs` for `machines.getOverview`. The
environment role this binary once had (`nessa env serve`, `env dial`, `env
grant`, its lease protocol and host installer) is retired: every gateway runs
only its own agents ([ADR 1417](../adr/todo/1417-gateways-everywhere.md)).

`crates/nessa-auth` is a workspace library with provider-neutral identity,
directory, and offer use cases over `crates/nessa-auth-ports`. See its
[module and collaboration guide](../../crates/nessa-auth/README.md).
`crates/nessa-auth-pairing` holds device pairing (`domain/pairing`,
`application/pairing`, `adapters/pairing`) and organization statement signing
(`adapters/org_statement`).
`crates/nessa-auth-adapters` (`layer: "adapters"`) holds the local credential
registry (`local`), embedded Cedar policy evaluators (`cedar`), and offer
policy evaluator (`offer_policy`); only composition (`nessa-server`) depends on
it in production, and it accesses internal store helpers gated behind
`nessa_auth::for_stores` and `nessa_auth_pairing::for_stores`. `nessa-gateway/src/product` owns the guarded wire
profile; composition injects its providers. See
[local authentication](../adr/done/0010-local-authentication.md). Hosted identity
providers remain future adapters.

Today the product socket and read-access adapter classify manifest method strings
separately for handler routing, response capacity, execution capacity and paired admission, with
fallbacks for some choices. [ADR 921](../adr/todo/921-close-product-method-classification.md)
proposes generated closed method identity and one exhaustive gateway-owned plan
([source catalogue and migration](../design/product-method-classification.md));
it is not implemented, and the manifest remains the owner only of wire names,
parameter shapes and requested grants.

`application/credential_registry.rs` owns the secret-free refusal facts and
audit port for a registry authority file that cannot be trusted. The local
registry adapter keeps one content-validation path and translates
private-storage refusals at the same open boundary: it reports the exact path,
the registry-or-lock role, and a bounded syntax, schema, invariant, size, or
storage fault and never rewrites the rejected file. The application derives the
role-specific preserved transition, so a lock refusal does not claim registry
state was read. `adapters/local/registry_refusal_audit.rs` records the target,
before/after meaning, cause, and known initiator outside the untrusted registry.
It creates and publishes only beneath the verified auth root, syncs each parent
after creating its child on Unix, applies the Windows guarantees described
below, and reports a sink failure beside the primary fault.
Server composition supplies whether the open came from gateway startup,
automatic provisioning, or an explicit local command.

`crates/nessa-agent-credentials` is the smaller pure domain consumed by the
gateway credential-source adapter and desktop credential writer. It owns
the immutable validated credential text, API-key/OAuth meaning, the explicit
Claude/OpenCode credential identity, and the durable stage/instance namespace.
It owns no keychain, environment, provider, serialization, or filesystem code;
the gateway keeps those effects behind its own application port. See the
[crate map](../../crates/nessa-agent-credentials/README.md).

`crates/nessa-local-storage` owns native OS private-file mechanics shared by the
local auth, SDK session storage, and desktop credential adapters. It has no auth/domain policy
or Tauri dependency; callers inject the resulting adapters through composition.
Its default-off `physical-operation` feature owns shared Tokio admission and
captured-cleanup lifetime in `src/physical_operation.rs`. SDK/server adapters own
independent Worker instances and their typed port conversions. Central mechanic
tests live beside that source; source-included test-only capture/OS fixtures live
in `tests/support/physical_operation.rs`.
Each primitive comes in two forms: a path-based one for a directory whose whole
path the caller trusts, and a `_beneath` one that walks a relative path down
from an already-verified root, refusing anything that is not a private
directory of this user's and never following a symbolic link. A caller whose
tree can be written to by anything else uses the second.
`create_directory_exclusive` creates one new private directory and leaves an
existing path in place. `create_private_directory_tree_beneath` establishes a
nested private tree one name at a time. Unix syncs each parent before descent and the final leaf before
success. Windows revalidates the anchored tree because it has no directory-fsync
equivalent; sinks flush record files before atomic publication. The
[storage owner](../../crates/nessa-local-storage/README.md) documents native
publication and flush semantics.
`PrivateDirectory` is the narrower retained-authority API for a store that scans,
locks, opens, and publishes repeatedly in one directory. It preserves the original
root, directory chain, and native identities; each enumeration owns an independent
non-atomic cursor, and every file operation takes one native component. Exclusive
publication refuses occupied names; replacement atomically replaces a name or
publishes an absent name. Both return the still-open destination handle. A failure after
rename retains that published fact separately from its failed acknowledgement, while
a pre-rename cleanup failure stays separate from the primary failure. On Unix the
caller must hold its stable lock across each residual leaf check/effect interval; on
Windows non-delete-sharing handles pin the directory chain. Binding checks are
acknowledgement checkpoints rather than continuous attachment. Windows `sync` only
revalidates binding and does not claim directory durability or arbitrary power-loss
survival. See the [local-storage module map](../../crates/nessa-local-storage/README.md#module-map)
and [retained publication design](../design/retained-directory-publication.md).
`PrivateDirectory::open_root` retains an existing caller-trusted private root;
`open_directory` carries that captured ancestry into an existing child. Backup
verification uses these read/search acquisitions for manifest reads, enumeration
and body access, including cuts without a records directory. Neither acquisition
creates storage or repairs permissions.

On Unix, `create_private_directory_path` and `PrivateDirectory::open_path` retain an
absolute private store through ordinary locator ancestry. System and account
ancestors may use normal read and execute modes when they are owned by root or the
current user and are not group/other writable; the private leaf remains owned by
the current user at mode `0700`. Creation, parent synchronization, traversal, and
later binding checks all use directory handles without following links.

`crates/nessa-data` is where every context keeps its tables. `src/local/` opens
one private SQLite file: a private directory and file through
`nessa-local-storage`, foreign keys, a rollback journal synced in full,
`secure_delete`, optional encryption, and the context's schema at the version its
definition states. `src/sql/` is `SqlStore`, one fenced store written once for
SQLite or, with the `postgres` feature, Postgres. Both bring an older store
forward by the steps its schema carries and refuse any other version. The
crate owns no context's tables; each context owns its schema and its steps. See the
[data crate](../../crates/nessa-data/README.md),
[its rules](../../design/features/gateway/data-crate.md) and
[ADR 196](../adr/done/196-conversation-metadata-database.md).

`crates/nessa-protocol` is the contract between the gateway and its clients:
what both ends of a gateway connection agree on and nothing only one end does.
It holds the wire frames and generated payloads (`protocol/`), the product
contract's close policy (`product_contract/`), the handshake rules and the capped
read encoder (`product/`), native pairing framing, codec, channel and
socket (`pairing/`), and the monotonic `Clock` port (`clock.rs`). The conversation read model is
[`nessa-session-view`](../../crates/nessa-session-view/README.md), and agent names are
`nessa-types`. `nessa-server` depends on it; it depends on neither the gateway nor
any client. See the [protocol crate](../../crates/nessa-protocol/README.md) and
[ADR 483](../adr/done/483-protocol-and-client-core-crates.md).

`crates/nessa-gateway-endpoint` owns the bound local endpoint, per-process
identity, application publication/discovery ports, and private-file adapters.
Its immutable domain values live under `domain/value_objects/`: `endpoint.rs`
validates the listener and process identity, while `advertisement.rs` enforces
agreement between that endpoint and optional desktop-managed identity. Tests
mirror those responsibilities under `tests/domain/value_objects/`.
File adapters require an already-created, current-user-private data root and
resolve the stage and instance namespace beneath that root without following
links. Server credential provisioning establishes that root on a new install;
an existing permissive or redirected root is refused.
Server composition publishes the actual listener address atomically beside
`gateway.log`; local Rust clients accept it only when every identity field agrees
with a bounded unauthenticated `/health` response. This correlation rejects stale
and mismatched listeners but is not authentication. `nessa-server` and the desktop
host compose the shared ports without depending on one another, and the Node
client is held to the same canonical record by the cross-runtime fixture in
`protocol/fixtures/gateway-endpoint.json`.

Workflows ([rules](../../design/features/gateway/workflows.md)) are three crates.
`crates/nessa-workflows-core` has the values, what is missing from a workflow, which
way a run goes, the life of a run and when a workflow starts by itself (`schedule.rs`),
with no I/O. `crates/nessa-workflows` has the use
cases: `application/workflows.rs` is what a caller may do, `tending.rs` keeps each open
run going, `step_work.rs` does one step, `scheduling.rs` starts what is due, and `engine.rs`, `store.rs` and the `Scripts`
and `Agents` ports in `step_work.rs` are what it needs from outside.
`crates/nessa-workflows-keel/src/infrastructure` fills them: `keel/` drives
[keel-rt](https://github.com/nessalabs/keel-rt) and its alarms, `sql/` keeps workflows, when each is due, runs and the
engine's state in one database, and `scripts/` runs a script in a process of its own
(`src/bin/run_script.rs`). `crates/nessa-gateway-work/src/workflows` answers the
`workflows.*` and `workflowRuns.*` calls, asks agents through the conversation
service, asks there what the maker of a schedule may do (`makers.rs`), and gives agents the `nessa-workflows` tools (`tools.rs`); and `crates/nessa-server/src/composition/workflows.rs` wires it. The page is
the plugin in `packages/nessa-client/examples/workflows`: `app/desk.ts` holds its state,
`app/follows.ts` keeps it up to date by following the list, the runs and one run
(`crates/nessa-gateway-work/src/following/workflows.rs` tells them),
`app/writers.ts` asks an agent to write and follows its chat, `app/model` is pure and `app/screen` draws.

`crates/nessa-simulators` uses the iOS simulators of this Mac
([rules](../../design/features/gateway/simulators.md), #2978). `domain/` holds the
values and the order of a list; `application/simulators.rs` lets one thing
happen at a time on one simulator, and a stop cut in. `application/repair.rs` sees that one can be used and mends its touch. The programs it needs are
behind the ports in `application/ports.rs`, and `crates/nessa-simulators-apple`
runs them: `xcrun.rs` asks Apple's Simulator which there are, turns them on
and off, makes one take touches again and takes a small picture of one, `start_screen.rs` tells Apple's start screen from any other, `node_helper.rs` runs one Node program for each simulator in use, `own_hand.rs` builds `hand.m`, the small program that touches a phone from inside, and `picture.rs`
reads the live picture from it. What a Mac lacks and how Nessa installs it
([rules](../../design/features/gateway/simulator-setup.md)) is in
`application/installs.rs`, over `xcode.rs` (which Xcode is used), `xcrun.rs` (iOS
and a phone) and `serve_sim.rs` (serve-sim from npm, by its hash); `mac.rs` puts
the programs together.
That program is `packages/simulator-helper`, built into `helper.mjs` there by
`pnpm --dir packages/simulator-helper build`; it
reads the screen and does input through serve-sim, which it loads from a folder. Its
`finger.ts` follows one finger step by step and lifts it when nobody tells about it any more.
`hands.ts` goes from serve-sim to `own-hand.ts`, which talks to that small program, when touch is switched off.
`crates/nessa-gateway-simulators` answers the `simulators.*` calls
and keeps the record of each turn on and off, each repair and each install, and
`crates/nessa-server/src/composition/simulators.rs` wires it. `crates/nessa-simulators-apple/tests/stand-in`
has an `xcrun` and a serve-sim for a machine with no Xcode.

`crates/nessa-messages` is the person's own text messages on this computer
([rules](../../design/features/gateway/text-messages.md), #3395): the `Library`
port and what it tells. `crates/nessa-messages-apple` reads the databases of
Apple's Messages and Contacts for it. In the Mac app `crates/nessa-messages-helper`
does that reading inside Nessa.app's own program, which the server starts for one
question, since macOS lets Nessa read and not the server.
The `Sender` port sends one text, by asking the Messages app through `osascript`, and
the `Orders` port writes each send down first, so that no text goes out twice.
`crates/nessa-messages-store` keeps those in `sent-messages.sqlite3`. A chat reads the
same record before its agent hears that a card's text was sent.
`crates/nessa-gateway-messages` answers the `messages.*` calls, wired in
`crates/nessa-server/src/composition/text_messages.rs`.

`crates/nessa-compute` rents machines from Boat, Modal and Lambda
([rules](../../design/features/gateway/compute.md), #2595). `domain/` holds the
values and the plan of a group; `application/compute.rs` starts, stops and
sweeps groups through the `ComputeProvider` port, `application/jobs.rs` makes
long jobs out of its commands, and `application/audit.rs` is the port their
evidence goes to. `infrastructure/lambda.rs` uses `crates/nessa-lambda-client`
(Lambda's API, with no knowledge of groups) and SSH;
`infrastructure/boat.rs` uses the client cloud boxes have;
`infrastructure/modal.rs` runs Modal's own JavaScript client in Node, once for
each call. That client is `packages/modal-client`, built into
`infrastructure/modal/helper.mjs` by `pnpm --dir packages/modal-client build`.
Machines are recorded only by their tags at the provider. `prices.json` is the
public price list, read from the main branch by
`nessa-gateway-machines/src/compute/infrastructure/prices.rs` and never built in.
`crates/nessa-gateway-machines/src/compute` keeps the accounts in the vault, decides
when one may be connected or let go, runs the sweep and writes the evidence to
`conversations/audit/compute`; `rented_machines` in `nessa-gateway-machines` answers the
`compute.*` methods from it, `crates/nessa-server/src/composition/compute.rs` wires it, and
`composition/machine_tools.rs` beside it is the built-in `nessa-machines` tools an
agent in a plugin's chat uses.

`crates/nessa-images` fits one image to a consumer's limits: it reads the
encoding from the bytes, turns the image upright, scales it down, and converts or
compresses it to PNG or JPEG, or says by type why it could not. It knows nothing
about agents, models, or conversations, does no I/O, and keeps no state. It reads
the common encodings with its own decoders and hands what only an operating
system reads well (HEIC, AVIF, JPEG XL, PSD, camera RAW) to a `PlatformDecoder`:
ImageIO on macOS under `src/platform/`, none yet elsewhere, where those are
refused by type. Two gates stand in front of a system decoder: `src/sniff.rs`
puts to it only bytes that begin like one of those encodings, on every system
and in front of a test's substitute, and the macOS adapter decodes only what
ImageIO itself names as one of them, so a PDF is refused rather than rendered.
`src/budget.rs` holds the one pixel and memory budget every decoder is held to
before a pixel is read, and an image that would pass through unchanged is
decoded whole first (`src/jpeg.rs` reads a JPEG strictly). Tests substitute the
decoder; `tests/memory.rs` covers the budget from headers alone and
`tests/macos.rs` runs the real decoder. The
numbers are the caller's: the gateway takes them, per upload, from the
`imageInput` entry of the conversation's own model in the current catalog
snapshot, the one place image limits are recorded.

## Browser sessions

Browser sign-in lives in three places. `crates/nessa-browser-sessions` is the use case:
`application/` signs a browser in, reads and ends its session through the port
`SessionStore`, asks the port `TrustedOrigins` whether an origin may hold one, and keeps
the waiting login codes; `domain/value_objects/` owns the session state, its exact
HTTP(S) origin and its rolling idle lifetime. `crates/nessa-browser-session-store` keeps
the sessions and why each one changed in a bounded SQL journal, and in memory for tests.
`crates/nessa-gateway/src/browser_session/entrypoint/http.rs` translates cookies and
requests. `nessa-server` opens the journal, and
`composition/browser_sessions.rs` says which refusals stop the gateway for good. The entrypoint's module map
exports handlers and origin checks. Composition enables plain browser HTTP only
for a dev/CI gateway bound to numeric loopback. Server
composition chooses storage. The product socket retains mandatory authentication
and per-operation authorization for both native and browser sessions. Browser
storage retains only the credential ID, bound origin, and idle-lifetime evidence;
the auth registry resolves current identity and access state on every admission.

## Native device foreign adapter (in development)

`crates/nessa-device-client` generates C/Swift declarations over the no-CLI shared
client core. `src/saved.rs` owns foreign historical selectors and immutable
snapshot handles; it delegates cache/fold/progress decisions to the existing
retained owner. `src/infrastructure.rs` provides injected platform clocks at the
foreign construction boundary. Tests follow the same feature in `tests/saved`.
The `bindgen` binary is optional host tooling, not a native runtime dependency.
`src/session.rs` coordinates one physically admitted private scope and delegates
status/purge/binding/read decisions to core. Its clock/socket/entropy inputs are
injected; `src/native_session.rs` and `src/failures.rs` own immutable foreign
representations. Public intent fields delegate to Auth's immutable historical
correlation, and saved cursor restoration delegates Id validation to sync;
neither creates authority. Admission/failure/correlation tests live in `tests/session`.
`src/native_product.rs` owns immutable actual product Ready/ticket/completion/event
views, delegating wire bounds, request IDs, pump lifecycle and permit accounting to
core. `src/session.rs` registers the original product child before start and joins
it before private-state disposal, including teardown-only poisoned-lock recovery.
The pure `SessionProduct` holder keeps the injected native clock independently of
the parent; the foreign relative wait captures one absolute deadline for core.
`src/native_owner_phone.rs` maps bounded unique discovery through the canonical
protocol owner and exposes immutable original preparation proof. Initial/restore
calls share the same combined private store and delegate durable key/signature
production to core; no network enrollment, issued credential or Ready is invented.
`tests/session/owner_original.rs` holds actual FS publication/admission/close with
injected entropy/socket counters; `tests/session/owner_proof.rs` crosses actual cold
private state and the public foreign proof/error/close-observation boundary.
`SessionCloseObservation` derives release under the existing driver lock after
actual join/destruction, independently of retained Product/Damaged errors; an
unknown poisoned empty slot stays unconfirmed. No new mutable cleanup flag exists.
`src/serialization.rs` owns the shared capped saved/product JSON-copy writer;
`tests/product/serialization.rs` covers exact limits and canonical growth without
changing captured native facts.
`tests/product/parent.rs` and `tests/product/fixtures.rs` exercise actual pinned TLS,
private-scope retention and escaped foreign facts/permits. These additions do not
compose Swift product waiting. `src/native_owner_recovery.rs` exposes immutable
pinned recovery and independent exact local adoption failures, without a seed,
bearer or parent lease. `SessionStatus` distinguishes current ReadOnly and original
OwnerPhone outcomes; missing original state cannot fall through to ReadOnly.
`tests/session/owner_recovery.rs` crosses actual private FS, pinned compact TLS,
contradictory valid saved records, held publication/close, reader refusal recheck,
terminal purge/removal and actual product Ready. Authorization/app Send and the
changed generated Apple ABI remain separate integration gates.
The admitted `local_enrollment` publication transfers an owned private-record seed to
the Auth native identity adapter and returns only public key/pin/intent and optional
issued selectors. `tests/session/local_enrollment.rs` covers records, failures,
reopen/retry and private admission/drain; Auth's TLS adapter owns the shared key
representation conversion. The server's
`tests/composition/read_only_online/native_session.rs` drives the actual paired
gateway and the optional generated Swift probe under `crates/nessa-device-client/tests/swift`.
Its `native_session/clock.rs` holds controlled elapsed time and a failing wall-time
watchdog for refusal and budget ordering; the contract is in
`docs/design/native-session-verification-997.md`. `NativeSession::open_with_clock`
accepts the protocol clock at composition; `open` keeps the production default.
The [two-process pairing check](../design/auth/tunnel.md#paired-gateway-and-relay-check)
in `tests/composition/read_only_online/relay_reading/product.rs` pairs the native
client with a child hosting the gateway and relay. It checks authenticated reads
across routes and rejection of a corrupted TLS handshake.
Core's `retained/active.rs` validates fresh status against the current immutable
issued record before product selection. Release Apple packaging is verified.
`NativeSession` binds a `PhoneLease` to the issued receiver and refuses a
replaced stamp before a saved read or held-file fetch. A successful purge
releases the lease even when the status has no observation. Catalogue presence and
artifact freshness are on that same session. A local match reports the session
clock. This module does not supply native
authority from a panel token or an arbitrary saved cache target. Physical-device
execution remains unverified.

`swift/NativeSessionWorker.swift` is the generated API's dispatch adapter: one
admission reserved before enqueue, a per-call stop latch and a cancellation-independent
close task. Per-operation capture overloads translate bounded immutable snapshots
inside that same admission, including serialization/decoding. Verification holds
actual private scope locks through physical calls and captures until drain.
Its original prepare/restore/recovery calls use that same parent admission;
close capture preserves native-confirmed physical release independently of a
historical failure. `swift/NativeProductWorker.swift` dispatches the actual product
child. Ready and events each admit one waiter and refuse a second as busy.
`swift/ProductSubmitLane.swift` runs one submission hand-off at a time and keeps
later submissions waiting in arrival order until that hand-off returns; it does
not refuse them and it does not wait for the reply. Native tickets
settle on an independent concurrent wait lane; their captures retain native count/byte
permits, original UInt64 identity and typed settlement. Synchronous close wakes
native I/O before physical drain joins those captures. Neither wrapper allocates
transport IDs, implements request deadlines or copies private device keys.
`scripts/build-native-device.sh` generates a local Apple Swift package/XCFramework
from a frozen checkout; generated declarations remain build output, not hand-edited
source. The phone publication lease, catalogue presence and held-file fetch are
the retained repository this package exports. A product iOS application is not
in this repository, and physical-device execution remains unverified.

## Reusable local vault

- `crates/nessa-vault-core`: password, waiting and recovery-code rules, no I/O, with
  Kani proofs beside each.
- `crates/nessa-hpke`: seals bytes to an X25519 public key; used by the vault's
  recovery lock and the gateway's webhook inbox.
- `crates/nessa-vault`: domain passphrase/name/secret and recovery values;
  application repository, clock, entropy, key-store and audit ports plus lease
  lifecycle; `named_secret.rs`, one entry handed out alone (`SecretStore`,
  `VaultSecret`); infrastructure Argon2id, authenticated encrypted file, saved count of
  wrong passwords and bounded secret-free audit journal. Its README
  maps the shared contract and regression tests.
- `crates/nessa-gateway-machines/src/local_vault`: the `vault.*` methods, the guard that
  closes a connection's vault session, `OnVaultOpened` (what waits for the vault to open),
  the verified legacy import and its OS source adapter, and the key-store entry holding
  this computer's vault key. `composition/vault.rs` constructs it independently of providers;
  `composition/vault_session.rs` owns the bounded anonymous-pipe command bridge.
- `crates/nessa-gateway-machines/src/named_secrets`: keys kept under a name for agents
  (`secrets.*`), those in memory and the vault entry `named-secrets`, with their policy
  and record. `composition/secret_tools.rs` in `nessa-server` is the `nessa-secrets`
  built-in that runs a command with them.
- `src/desktop/secrets`: finds keys in a message (`model/find-secrets.ts`), the step above
  the composer (`model/secret-step.ts`, `application/secret-step-run.ts`, `ui`) and the
  gateway adapter. All of the step loads after the window opens (`ui/secret-step-parts.ts`);
  `application/secret-step-door.ts` holds a message sent before that. `settings/ui/saved-key-rows.tsx` lists them under Settings › Security.
  `ui/key-ask-view.tsx` is the key an agent asks for in the chat, `ui/chat-keys-view.tsx` the
  keys of one chat ([plan](../../design/features/gateway/chat-secrets.md)).
- `src-tauri/src/vault`: typed host connection port, retained child adapter and
  trusted-window command. Host composition injects endpoint and credential ports.
- `src-tauri/src/doc_keys`: the keychain entry with the key for what this
  computer keeps of live documents, one for each gateway, and the
  trusted-window command `person_key`.
- `crates/nessa-keychain/src/quiet`: the desktop app's way to a keychain item, without
  macOS dialogs; it replaces an item that a build with another signature saved.
- `src/vault`: application dialog controller, gateway/native adapters, and UI.
  `settings.ts` is what Settings draws from it; each window hands `VaultProvider`
  the dialog, so the desktop window can load it when it first opens.
  No UI or RPC exposes stored secrets. The `vault-*.ts` stories
  in `verification/eval/desktop/stories/` drive the dialog in a browser, with a
  stand-in vault or a built gateway; they do not cover the native lease.
