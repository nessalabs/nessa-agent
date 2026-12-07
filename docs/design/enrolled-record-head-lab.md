# Enrolled record Head lab (#1378)

The lab uses the workspace's single Sync Engine pin
`341c9b844257403bb297f27d7ed9aecbe93e4406` (Sync Engine #121) and the same typed
scope as an ordinary Product read. A supplied scope is a selector, not a grant.
The typed native carrier is off by default. An explicitly configured test or
development gateway can mount it with `native.recordCarrier: true`. The fixtures
exercise that same startup path. No stock client switches to this carrier.

The existing `read_only_online` fixture already starts a gateway with the
real listener, relay, credential registry, receiver authority, Cedar and SDK
record source. It pairs its own device, approves consent, and stores one local
device key and the gateway pin. Reuse that fixture and its existing grant;
do not pre-approve a new credential or take a second listener.

| State | Input/decision | Next state and effect | Required lab evidence |
| --- | --- | --- | --- |
| Dial selected before connection | Direct or forced local relay | Verify the existing native TLS key and exact gateway pin; both routes use the same connection owner. | Split direct and relay-only legs; same enrolled device and source identity. |
| Native TLS established | Explicit `openRecordCarrierV1` envelope | Handle one bounded native opening, retain its original TLS and existing wake/permit owner, then give bytes exclusively to the selected codec. The ordinary product selector stays unchanged. | Disabled fixture route refuses; the default paired product read remains unchanged. |
| Probe opening | Named issued credential, checked on the just-proved key by the current product verifier and `AuthenticateSession` | Capture existing authenticated context. No scope, source or subscription grant comes from the selector. | Enrolled credential admits; revoked credential or missing current grant refuses the normal read. |
| One selected scope | Current `AdmitPassiveRead(RecordHead)` then one bounded `ReadRecords(Head)` | Obtain the physical identity from the existing record source, correlate exact receiver, access epoch, conversation and scope. Bind/Head consult the same authorization owner before acquisition and release. | Exact semantic head matches the existing authorized product read; no cache/checkpoint effects. |
| Head returned, unsupported, refused, timeout or closed | Result accepted or failed | Close this probe. Never reopen on the product protocol or reacquire a new credential. | Receipt or typed terminal result within the fixture deadline; no fallback dial. |

On direct or joined relay, the first `openRecordCarrierV1` envelope selects
one exact conversation scope and explicit `head` or `page` mode. The existing
native framing replies `recordCarrierV1Accepted` only after current enrollment
and requested Product operation admission. It is not a source identity
receipt; NSR1 Bind still checks the real physical scope. A refused or disabled
selection gets only the existing redacted `refused`, and closes. An older peer
or an unsupported version never starts NSR1 or falls back to Product. The
tunneled carrier remains unsupported.

The lab preselects a conversation and obtains its exact scope via the
existing authorized discovery path. Record discovery is not a claimed
cold-open optimization. The new request must not be given a value that
stands for a host claim about source origin. The source owns physical origin,
stream, incarnation and schema; Auth owns credential and receiver access
epoch. The negotiated `Bound` Head is advisory too.

Reuse the existing native worker's finite phase deadline (or shorten it),
existing connection permit, the existing gateway record semaphore, and
shutdown wake. Do not add a detached Tokio worker, nest TLS or switch after
the product stream began. The binary phase is one opt-in connection with one
advisory HEAD_CAP; Bind's own Head authorization is still mandatory. In
HEAD-only mode the adapter denies Page and unselected operations.
The existing physical source refuses pruned streams; HEAD_CAP publishes only
the correlated scope and position, with no extra capability requirements for
this schema. It does not claim an origin epoch or offer writes. The upstream
#121 operation callbacks do not authenticate Nessa callers.

This is not production negotiation, cross-OS or iPhone acceptance, continuous
Follow, catalogue, an origin-epoch migration, or a page/durable-cache claim.
The local relay is real and opaque, but does not constitute a deployed relay
or a weak-link performance result.

The integration test is
`composition::read_only_online_tests::relay_reading::record_head::enrolled_head_matches_the_existing_product_read_on_direct_and_relay`.
It obtains the exact scope from a separately authorized old-path read,
then compares the two binary replies to that checkpoint without moving
it. Both routes refuse when the selector is not installed; the ordinary
product path still reads successfully. The real credential store revokes
the same device. On direct and joined local relay, pinned enrollment status
returns the exact correlated terminal cause `CredentialRevoked`. The
separate probe receives the redacted native selection refusal and then closes
without an NSR1 byte. A timeout is not accepted as evidence. This test does not qualify revocation mid-frame.

## Explicit two-page restart fixture

The Page fixture selects `mode: "page"` on the typed v1 opening; the Head
fixture explicitly selects `mode: "head"`. Both use one finite native TLS
connection, one exact conversation scope, and (in Page mode) one Page
allowance per connection. Opening proves the original enrolled
TLS device; current credential, receiver, access epoch and grant checks use
the ordinary Page authority. Limits come from the existing Product record
ceilings; this receipt requests one record per page. The binary session does
not fall back to Product. The codec also maps its combined OPEN to the Page
permission; this fixture only sends fixed-target Pages.

Each Page uses the existing gateway physical record worker and one existing
global permit. The operation view keeps that permit through canonical
encoding, but releases it before the writer can send a byte. If the physical
wait is uncertain, the worker keeps its lease and this connection can admit
no further source reads. The fixture does not retry that case.

For each route, the fixture commits exactly one bounded row, closes the
connection, and reopens the same SQLite cache after a gateway restart.
A fresh pinned connection fetches the next row with the saved cursor. The
existing retained pass and cache own validation and commit. Both prefix rows
must match positions, IDs and bytes from the ordinary authorized Product
read. The receipt reports actual decoded payload and protocol byte counts;
it excludes the underlying TLS and relay carrier bytes. This is a two-page
prefix, not a full download, mid-frame loss, live failover or performance
qualification.

The ordinary Nessa receiver/access epoch gates a product grant. It does
not prove an origin authority epoch, and cannot substitute for a separately
trusted origin claim/ledger and stamped receiver commit. Catalogue reads
retain their separate scope, permission, manifests and deletion coverage.

## Retained native session pilot

This verification-only path reads a warm, already-held conversation. Keep the
native session as the one owner of the retained checkpoint and current phone
binding. The pilot does not replace Product refresh, pair a device, or create
or upgrade a cache. It reopens only an existing current-schema file after Bind.
Direct and relay are explicit choices,
not fallbacks. A normal carrier admits one Page; an explicitly configured
test fixture can exercise two on one connection. The test-only commit intent
exposes the exact page plan at admission so the fixture can compare what is
about to be published with the expected cursor and payload.

| State | Event | Effect | Evidence |
| --- | --- | --- | --- |
| Warm cache holds the conversation | Approved route selected and current pairing is active | The exact held scope and issued receiver are checked under the existing native session. | Warm direct and relay cases compare committed rows with independent gateway reads. |
| Route or scope cannot be admitted | Scope, pin, or current pairing is refused | Do not enter the record phase or choose another route. | Joined status and enrolled Head fixture checks. |
| Held checkpoint missing or unreadable | Attempt to reopen or load it | Refuse without rewriting checkpoint or retained rows. Ordinary refresh owns recovery. | Client-core held checkpoint regression checks no publication or repair. |
| Page not admitted for publication | Stop or deadline wins | Return without advancing the retained checkpoint. | The pre-stopped native case preserves the original checkpoint; the joined status tests cover stop and deadline ownership. |
| Page admitted for publication | Observer stops or later close fails | The admitted transaction still owns its outcome. A successful durable commit is not reported as an uncommitted read. | The cache admission and original checkpoint owner checks preserve the admitted outcome. |
| Checkpoint is durable | A new session reopens the same cache | Resume at the committed checkpoint without replaying the retained prefix. | The direct and relay restart case, and the separate Swift relay verifier's reopened SQLite contents. |

The opt-in Swift verification exports are not part of the stock ABI. The
default gateway leaves the carrier off and the installed app does not select it.
The shipped Product flows in the Sync state atlas and the desktop gateway
pairing and linked-devices flows are unchanged.


## Issued owner over an explicit carrier

The opt-in native entry reuses the same receiver stamp, exclusive session
owner, and held scope. It does not use ordinary enrollment Status for an
issued owner. It recovers the exact signed original under pinned TLS, then
uses the current correlated issued credential in the same physical worker.
Both legs share the same stop and absolute deadline. Direct requires the
original endpoint; relay is explicitly chosen by trusted local composition
and is never a fallback. The gateway still admits Bind and Page independently.

| State | Event | Effect |
| --- | --- | --- |
| Held receiver and scope | Route, original, issued record or recovery reply cannot be correlated | No record connection, settlement, or purge. |
| Correlated Active | Selected record carrier opens and Page is admitted | The existing strict warm-cache path may publish this Page. |
| Stop or deadline before record publication | No terminal observation was captured | Do not advance the checkpoint. |
| Correlated terminal observation captured | The issued binding still matches | No record connection; hand the observation to existing purge-before-end. This cleanup is independent of Page stop or expiry. |
| Terminal purge succeeded | Native session consumes the receipt | Release the receiver lease; a purge failure remains distinct and does not acknowledge enrollment removal. |

The disposable gateway tests issue a real signed profile and warm the same
cache through ordinary Product first. They exercise explicit direct and
local relay, two bounded Pages against independently read source rows,
and registry revocation with the retained prefix purged. These are not
iPhone or deployed-relay tests.

### App-facing native boundary

A matching development app may build the `joined-record-app` native
feature. The app gives the existing native session a conversation, its
already-bound receiver stamp, a stop latch, and an explicit route. Direct uses
the original endpoint. Relay is a concrete numeric destination selected by
trusted app composition, not the Product web tunnel. The retained core owns
endpoint validation for both the native app call and the transport. The native
session gets the gateway pin from the saved signed original, never from the app request. It does not
switch routes or invoke ordinary refresh if the selection is refused.

The app receives a typed held-checkpoint, status-only, refusal, read failure, or
Page outcome. `NoHeldCheckpoint` also covers a durable checkpoint whose cache
handle is not currently open in this session; it does not prove that no rows
have been saved. A local saved-transcript read opens the held cache before the
first Page and reopens it between Pages. It does not select another route or
perform ordinary refresh. A Page count of zero reports that no new Page was
committed.
A captured owner status preserves independent settlement
and purge facts. No default build flag, store, or app refresh path changes from
this bridge alone.

For development packages, run
`./scripts/build-native-device.sh FRESH_DESTINATION --owner-record-app`.
The option selects the same Rust feature on device, simulator, and macOS
and enables the matching Swift worker in the generated package. Omitting
the option builds the stock native library and worker. A consuming app
still has to explicitly select the development path for a warm conversation.

## Live pages on the explicitly selected carrier

The gateway must mount `native.recordCarrier`. An enrolled caller selects
`mode: "livePage"` on the pinned channel and waits for explicit acceptance.
The grantor admits the current receiver and conversation before installing the
SDK's conversation-specific commit watch. Binding verifies the actual source.
Both record head and page permissions are checked throughout each armed
request, including after a missed wake and at fragment egress. The server
rechecks an idle request every second and ends an empty read after two
seconds, subject to source, authorization and native I/O deadlines.

A warmed Rust peer can call `RetainedCache::open_live_records` and
`retain_next`. The subscription borrows the existing cache. Each call reloads
the durable position, gives credit for one bounded page, and validates, folds
and commits the result in the ordinary SQLite transaction. An error retires
the binding. Opening again loads the stored cursor.

The development `joined-record-app` package also accepts
`LiveDirect { pages }` and `LiveRelay { address, pages }` at
`NativeDeviceSession::catch_up_owner_record`. These select the issued owner's
existing enrollment, profile pin and held target before opening live delivery.
A positive page budget permits successive arms on one record connection.
The call returns after an idle page or the requested number of credits.
Its existing five-second episode also bounds status, setup, waits and transfer.
A failure after an earlier commit leaves that commit in the cache. The next
operation reads the durable position. The existing Direct and Relay selections
still request an ordinary fixed-target Page.

A desktop with an existing native peer enrollment asks for LivePage support
when it opens its authenticated Product grant subscription. By default the
origin advertises its mounted carrier only to an enrolled peer credential.
An older origin rejects the new option. The follower opens the ordinary
grant subscription once on the same connection and keeps copying through
Product until a later authenticated connection reports support.

An admitted conversation view can lease its exact retained scope while the
same socket's window publication shows that conversation in the focused
pane. The follower still needs explicit acceptance for that exact binding
before taking ownership of record delivery.

The grant-control connection continues processing withdrawals while a worker
receives a bounded live page. The existing cache writer applies the page with
its current scope and grant admission, then uses the committed-transcript
wake to refresh the view. Product keeps copying until explicit LivePage
acceptance. Leaving the focused pane withdraws its lease and resumes Product
for that scope, even while the ordinary view subscription stays warm.

Set `native.desktopLiveRecord` to `false` on the follower and restart to
roll back desktop LivePage. Set `native.recordCarrier` to `false` on the origin
and restart to turn off the carrier there. Omitting the origin flag allows
LivePage only for enrolled peer gateways and leaves development Head and
Page modes behind explicit `recordCarrier: true`. The development native
app can select its ordinary fixed-target Page route independently.

The production Chromium check uses two disposable direct-linked gateways. It
waits for an accepted native arm, sends a unique follow-up into the focused
pane, and counts the origin's Product record requests through the visible
paint. It then moves focus and checks that Product copies another follow-up
while the shared view stays warm.

```bash
cargo build -p nessa-server -p nessa-mcp
mapfile -t skip < <(node --input-type=module -e "import { KNOBS } from './verification/desktop/scripts/lib/stress-plan.mjs'; for (const name of Object.keys(KNOBS)) if (!['seed', 'sharedChats'].includes(name)) console.log('--' + name + '\n0')")
pnpm test:e2e:stress --only sharedChat --desktopLiveRecord --mode prod --engine chromium --channel bundled "${skip[@]}"
```
