# 1152. A passphrase unlocks one app-lifetime local vault

- Date: 2026-10-26
- Status: accepted; implementation in progress
- Issue: #1152; builds on #1137

## Decision

One namespace-scoped vault owns reusable named secret entries. GitHub sign-in
and the separate SQLCipher inbox key are its first consumers. The password derives a key with Argon2id;
authenticated encryption seals every durable entry. A password of 15 characters
or more opens the vault alone, and one of 4 to 14 also needs this computer's own
key ([short passwords](#short-passwords-and-the-recovery-code)). No passphrase,
unwrapped key or decrypted entry is saved in configuration, UI persistence or
logs. Tests compose private temporary vaults and injected entropy, without OS
keychain prompts. Cloudflare remains Free with managed at-rest encryption.

The gateway owns vault persistence and its narrow internal secret-entry ports.
Only setup/unlock/lock/status cross the existing authenticated product socket;
there is no read-secret wire operation. Existing Cedar credential-management
admission authorizes those operations. A retained native-host product connection
owns the unlock lease, across onboarding, window hiding and webview reloads.
Closing that connection, including host crash, clears the gateway's vault key.
A browser development surface owns its own connection lease. A gateway restart
also requires unlocking again. Already-admitted operations may finish; credentials
already given to an agent cannot be recalled from its process environment.

Extract the existing local product transport before changing behavior. The native
host retains a `nessa vault session` child over private bounded stdin/stdout; its
product socket owns the unlock. Closing the parent pipe closes the child and its
socket, including host crash. This reuses the Rust client through the bundled
binary without raising the native host's declared Rust 1.85 floor to the client
library's 1.89. Passphrases and credentials travel only over anonymous pipes, not
arguments, environment variables or files. UI dialogs use one reusable
vault port and hold passphrase input only in transient component state. Onboarding
sets up the vault; protected GitHub access requests an unlock when needed.
Existing OS entries are read only for an explicit one-time verified migration;
apart from the computer's key for a short password, normal setup and operation
never access a keychain.
An unavailable legacy key needed for existing ciphertext refuses migration and
preserves source data. There is no silent reset or plaintext key-file fallback.

## Short passwords and the recovery code

Decided 2026-12-22: a person may choose four digits. At the vault's hashing cost
ten thousand codes take about half an hour to try, so a short password must never
be the only thing protecting a copied file.

| Part | Decision |
| --- | --- |
| Computer key | 32 random bytes under their own name in the OS key store, mixed into Argon2id as its secret. Made once per vault folder, read back after saving, never replaced or deleted by Nessa. |
| File | A random data key encrypts the entries. A password lock and a recovery lock each hold a wrapped copy of it. The whole header is authenticated with the entries. A vault without a recovery code keeps the first layout, where the password's key encrypts the entries directly. |
| Recovery code | 128 random bits and 12 check bits as 28 letters and digits. It makes an X25519 key pair; the vault stores the public half and a copy of the data key sealed to it. The cloud account key is locked to the same half, so one person keeps one code. |
| Order | The code is made, typed back, and only then locks anything. A short password needs a confirmed code. |
| Retiring | A new password, a new code or another computer's code makes a new data key, so an old copy of the file with an old password opens only old data. |
| Tries | One count for the vault, saved before each try when the vault needs the computer's key. Five wrong tries wait 30 seconds, doubling to an hour. A restart starts the current wait again. |
| No key store | Only a password that opens the vault alone. Servers are unchanged. |

Rejected: counting wrong tries on the server, because whoever runs the server
could skip the count; a second layout for every vault, because servers and
existing vaults gain nothing from it; and a secret derived from the code stored
in the vault, because a public half does the same without another secret.

The state pages own the orderings: [ways in](../../state/services/gateway/vault-locks.md),
[wrong passwords](../../state/services/gateway/vault-guesses.md),
[the account key](../../state/services/gateway/vault-code-follows.md).

## Ownership and ordering before code

| Case / ordering | Required result / regression |
| --- | --- |
| Fresh onboarding setup | Publish encrypted vault durably before reporting unlocked; confirm passphrase in UI |
| Weak, oversized or mismatched passphrase | Refuse before crypto/persistence; publish bounds from one contract |
| Two setup attempts / lost setup reply | Never overwrite; same passphrase can reopen the committed vault |
| Wrong passphrase / modified ciphertext / truncated file | Refuse, preserve bytes; no new key or empty-vault fallback |
| Concurrent guessing / long KDF | One bounded KDF at a time; typed busy and a growing wait for the whole vault |
| Unlock completes after session closes | Unique connection-owner guard invalidates lease independently of cloned request state; publication rechecks liveness |
| Native onboarding hands off or a webview reloads | Host retains the same lease, without persisting the passphrase |
| Full app quit / native host crash | Socket lease closes and vault key is cleared; gateway may keep serving |
| Unrelated socket closes / old lease closes after newer unlock | Cannot lock the newer lease |
| Vault locks during provider sign-in / inbox access | No new protected reads; fence stale sign-in publication and clear cached token state |
| Already-admitted DB work or running agent at lock | May finish; no claim to erase copies already handed to those owners |
| Competing secret writes / disk failure / crash after rename | Atomic private file replacement under shared lock; next operation reads durable truth |
| OS entry imported / crash before old entry deletion | Verify encrypted receipt before deleting source; retry cleanup without overwriting divergent values |
| Legacy key unavailable / existing encrypted inbox key absent | Preserve legacy and ciphertext; surface migration/unlock refusal |
| Disconnect while unlocked | Delete GitHub sign-in and retained payloads, keep inbox key for encrypted audit |
| Locked startup | Keep ordinary workspace available; ask for unlock when protected data is needed |
| Vault setup without any agent/GitHub configuration | Compose vault first; onboarding is independent of its consumers |
| Direct CLI relay command | Explicit passphrase stdin, process-scoped lease; no secret in argv or environment |
| A second live lease requests unlock | Refuse ownership transfer while the first lease is live; another socket close cannot seal it |
| Secret-free audit cannot be written | Refuse setup/unlock publication; close still clears keys and reports failure after effect |
| Audit evidence while locked | Bounded private metadata journal independent of vault key; actor, namespace, operation/lease, before/after, cause/result, no secret bytes |
| A consumer fails to restore after unlocking | Vault unlock remains truthful and reusable; that consumer reports its own storage failure |
| Different namespaces / independent test instances | No shared keys, sessions or mutable process globals |

## Consequences

Nessa cannot recover a forgotten password; the person's own recovery code can open
the vault. Reset is not automatic and must not erase existing encrypted data. Historical plaintext backups remain
outside this migration. Only the GitHub/inbox keychain introduced by #1137 is
replaced now; the existing provider API-key consumer remains a separate future
vault integration. The vault's internal named-entry port supports that future
consumer without exposing secret values to the UI or adding it now.

An explicit lock increments the vault publication generation under the state mutex. A key derivation admitted before that lock cannot publish afterward, even while the same connection remains alive; a fresh unlock is required.

Round-one adversarial review adds these orderings before repair:

| Ordering | Required result |
| --- | --- |
| Owner closes while the publication audit is writing | Retain an unlock then compensating key-cleared record; inaccessible key is cleared even on audit failure |
| Device-code response arrives after lock, including lock then re-unlock | The old vault generation cannot publish Connecting or start polling; retain the admitted attempt's termination cause |
| Process restarts between audit writes | Persist an injected UTC observation time as well as the durable sequence |
| A secret value is formatted for diagnostics | The reusable wrapper renders only a redaction |
| UI recovery read completes after remount or a newer submit | Recheck request and revision after every await; only the current operation can publish |
| Native command deadline elapses while its child blocks | Cancel that request ID and kill only its owned child before returning; a late start checks cancellation, and later requests keep distinct IDs |

Native passphrase ownership is zeroizing from deserialization, before startup waits or early refusal.

## Consumer ownership revisit after review round two

The generic vault owns the unlock generation. GitHub may not infer session identity
from a boolean. Its retained sign-in and pending attempt each carry the immutable
generation that admitted them; restore captures one before IO. A stale generation
is retired before status, token, provider completion or a new restore can use it.
The credential-store port carries that same generation into every load/save/delete.
The vault compares it under the key mutex, atomically with entry access, so an old
completion cannot write or delete a new session's credential.

Cleanup is independent of the command's audit outcome. The unique connection guard
and explicit lock route both retire stale GitHub state even when key-close audit
fails. Retirement takes and aborts an old attempt once, retaining its original
operation/caller and a vault-locked termination cause. GithubAudit exposes a
blocking cleanup delivery for this synchronous lifetime boundary; its durable
adapter uses the same file writer as ordinary asynchronous records. No detached
UI task or unbounded cleanup queue owns this receipt. Failure clears secrets,
returns an observable refusal on explicit lock, and logs on a departed connection.

| Ordering | Result and owner |
| --- | --- |
| Lock then re-unlock before old cleanup runs | Compare held generation with current generation, retire only the stale cache |
| Old restore load answers after a new unlock | Drop its receipt; publish only matching captured generation |
| Old poll token save or rollback reaches storage after re-unlock | Vault rejects old generation atomically; newer entry survives |
| Key-close audit fails while sign-in is pending | Clear key, abort attempt and attempt its attributed durable termination independently |
| Repeated close/status/restore observes the same stale attempt | State is taken once; retain one termination receipt and its original caller/cause |
| Cleanup audit fails | Drop token/code anyway; explicit caller sees audit failure; no fake successful cleanup receipt |

Terminal sign-in ownership is transferred out of Connecting under its state mutex
before an asynchronous completion/end audit. Retirement and provider completion
therefore cannot both claim the same pending operation. During final persistence
the projection is signed out; only a matching generation's confirmed receipt
publishes Connected. Polling checks its operation/generation before each provider
request and after timer waits. An already admitted provider call may finish, but
its stale result cannot advance to another call or mutate storage.

Restore does not wait for the provider-command mutex: a departed session's network
request must not hold up a reusable vault unlock. Cache publication is one
application-owned compare-and-publish operation under the state mutex. Provider
success, provider failure, rollback, end and cancel all use that operation with
their captured generation. A restore never replaces a current-generation pending
or connected state. Its generation-scoped store load can finish independently;
an old command cannot then clear or overwrite the restored newer cache.

## Dialog placement

A protected-use hook captures the UI kit's nearest portal container. The root
vault provider owns one dialog but renders it in that requesting surface's layer;
a body portal would be hidden behind Settings. The GitHub row requests unlock
inside Settings, rather than in its root data provider. Leaving the surface
releases that placement and cancels an unsubmitted request; app-session key
ownership remains in the native host. No CSS z-index lookup chooses a surface.

A gateway restart can leave the retained child waiting on an already-closed
product socket. A redacted transport-unavailable reply drops that child. Status
may establish a fresh connection and retry once within the same native deadline;
setup/unlock/lock are not replayed. Cancellation is checked before any retry, so
a timed-out old request cannot create a replacement. A Settings-triggered unlock
uses its portal layer for both the unlock form and transport refusals.

Explicit lock fences publication and clears retained key state in one mutex scope; an observer cannot obtain a new generation for an old retained key between those effects.

## Round-three structural correction

Vault generation proves session identity, but does not order operations within
that session. Restore previously bypassed the sole mutation gate to avoid waiting
for a departed provider call. That exemption allowed a same-session restore to
revive a token after disconnect. Replace the process-wide mutation gate with a
generation-owned gate: restore, connect, disconnect, cancel and poll termination
all serialize within their captured generation; a new generation has its own gate.
Revalidate generation after waiting and keep atomic generation checks in storage.

| Ordering | Required result |
| --- | --- |
| Restore captures token, then disconnect arrives | Disconnect runs after restore publication and deletes both cache and persistence |
| Restore fails while connect arrives | Connect runs after restore refusal and retains its own attributed attempt |
| Old provider blocks while a new session restores | Different generation gates allow new restore; old publication remains fenced |
| Retained audit has illegal values or sequence | Refuse before replacement or retention; preserve original evidence bytes |
| Valid retained suffix starts above one or wall clock reverses | Accept; durable sequence orders observations, not wall-clock monotonicity |

Audit restoration validates the same bounded row contract as append. It checks
legal action/cause/result and target/state combinations, identity bounds and
contiguous durable sequence. It does not invent global ordering across concurrent
leases, authenticate same-user file edits, or infer absent rows outside retention.

## Approval receipts remain pending in the public status

CI rerun40446076479 reported a later GitHub-row failure after provider approval.
The following source ordering matches that symptom; its regression is tested
independently of attributing a precise interleaving to the hosted run.
The completion path took the pending attempt into its own terminal ownership,
then awaited audit and encrypted-storage receipts while projecting SignedOut.
A Settings poll during that interval stopped polling and could miss the later
Connected publication. Returning SignedOut before either receipt was a false
terminal result, rather than an authorization or persistence failure.

Keep ownership of the terminal operation in the completion task, but project an
explicit Saving state as Connecting while those receipts are pending. The saving
projection retains only immutable generation/code/deadline information; it does
not own another poll task or another terminal audit. Taking the attempt and
installing that projection must happen under the same state mutex. The existing
per-generation mutation gate still orders disconnect/cancel/restore with save.

| Ordering | Required result |
| --- | --- |
| Provider approved; Connected audit is waiting | Status stays Connecting with the same code; no token is exposed |
| Audit accepted; encrypted save receipt is waiting | Still Connecting; only both receipts permit Connected/token |
| Audit or save fails | Publish the existing actual failure as SignedOut; do not leave a permanent pending projection |
| Vault locks or its owner closes during save | Drop stale Saving projection; original completion owns remaining evidence, and its old-generation result cannot publish |
| Disconnect arrives during save | Same-generation gate orders it after save, then deletes the resulting stored credential |
| Denial, expiry or cancel | The existing terminal paths continue projecting SignedOut; Saving is specific to approved credentials awaiting receipts |

## Mainline integration before landing

The completion integrates current main at
`d0d253e0201d8644a47f001df97e17f39bb92545` into the reviewed vault/relay/Boat
stack. It preserves both existing contracts; it does not add a second credential
owner or relax approval, retention or stage boundaries.

| Concurrent feature boundaries | Integration invariant and verification |
| --- | --- |
| Mainline lease sources and Boat release worker | Publish a credential-free image for the exact compiled fingerprint; require the release worker to be available in CI and verify a fresh clone before pinning |
| Mainline web tunnel and relay TLS | Keep inbound WebSocket handshake plus outbound TLS; retain both typed product routes and CLI options |
| Mainline setup/credentials and app-session vault | Vault remains the GitHub/inbox credential owner; lock/close fences old generations; provider API-key storage remains separate |
| Channel file drops and Boat placement | Keep both independent UI groups and their browser checks; no implicit file mounting |
| CI runner changes and vault coverage | Keep the shipping Linux baseline and all eight vault-inclusive package selections; retain current aggregate checks |
| Mainline paired-channel catalogue fixture and Boat execution | Construct the existing Local execution value in the new fixture; retain grant-scoped channel IDs and prove the real socket test still compiles/runs |
| Mainline focus repair and protected-use dialogs | Keep #1171's bounded close callbacks and exact focus assertions; current main's linked-device contract remains intact |

Generated Rust/TypeScript product payloads are rebuilt from the combined schema
and manifest, not resolved by choosing one generated side. The final integration
gets a fresh source review, affected local checks and hosted full-platform CI.

## Retention-gap wire contract before mainline completion

The late external review found that Worker tests checked HTTP410 while native
catch-up tests injected a typed Gap directly. Neither crossed the actual JSON
boundary: the producer sends `expiredThrough`, but the native decoder expected
snake_case. This is a missing shared boundary receipt, not a new gap policy.
A shared protocol fixture now holds the producer/consumer spelling in place.

| Incoming receipt | Required outcome |
| --- | --- |
| Current-stage HTTP410 gap with camelCase watermark | Decode the typed gap; persist the encrypted gap before reporting it; reopening remains paused |
| No explicit owner acceptance | Keep the gap and original cursor; no replay request can silently skip it |
| Gap/acceptance audit sink refuses | Roll back the transition and retain its prior cursor/gap; replay succeeds after recovery |
| Explicit existing owner acceptance | Advance only to the stored watermark, then allow the next valid page to commit |
| Wrong stage/kind, missing or snake_case watermark | Preserve stage/type refusal; leave cursor and inbox unchanged; no compatibility alias |

The loopback transport tests use the injected HTTP client and private adapter
state; they do not weaken the shipping constructor's HTTPS-only origin contract.
TLS itself is outside this serialization regression. The worker release protocol
inputs are unchanged, so its published image does not need replacement.

## Current-main phone-file integration before landing

Main advanced to `41339b0ba52dbddb2441389c9ebce1e4f7426c9e` (#1159) while
the repaired relay head was in CI. Integrating that source keeps the reviewed
vault/relay contracts and the newly shipped provider-input contract together.

| Boundary | Required integration result |
| --- | --- |
| Lazy provider input preparation and Local/Boat placement | Retain the new input-file resolver and deadline/handoff ownership for the selected environment; preserve explicit uploaded-file intent and existing scoped SSH fetch; no implicit local-folder mount or credential forwarding |
| Native vault, relay gap and phone-file routes | Preserve current protected-session ownership, current camelCase gap receipt, audit/failure atomicity, and both product payload families |
| Shipping worker and new lease sources | Recompute the actual merged fingerprint and publish/verify its matching credential-free worker before pinning; do not relax the readiness regression or reuse an incompatible artifact |
| CI order and package coverage | Keep main's early strict Clippy and phone-stress ownership while retaining all eight vault-inclusive package selections and the shipping Linux baseline |
| OpenCode hosted configuration | Forward only the host's explicit scoped MCP relay through the shared credential-free `on_host` projection, alongside its workspace; retain the host private-home policy and no-relay omission contract |
| Generated product bindings | Regenerate from combined owner schema and generator; retain uploads plus workspace/vault fields without hand-editing generated output |

Fresh scoped integration/ownership review, affected checks, real worker verification
and hosted CI must refer to this combined source. Earlier source-specific evidence
remains historical and is not relabeled as validation of a later runtime.


## Daybreak defensive review follow-up — before editing

The fresh review at `079798f614e59f28848a27af8121befef5ee0349` found three
security gaps despite all twelve CI checks passing. The current source is not
approved to merge. The initial report is retained separately; the following
invariants govern the fixes and their closing review.

| Boundary | Required result and evidence |
| --- | --- |
| Boat environment admission | One complete admitted posture: agent credentials only, no GitHub/general/sandbox passthrough, environment contents, secret files, repository/setup injection, or unrecognized credential configuration. Check the current provider state at allocation and reconnection; bind received VM identity/version to the admitted snapshot before Nessa commands or MCP grants. Retain the actual target, refusal cause and cleanup observation on mismatch, including interrupted/failed audit or cleanup; never silently replace it. Existing unverified receipts must refuse authority while preserving their VM identity. Provider-side mutation during a name-based create remains a trust boundary, not an impossible atomicity claim. Hostile configuration/drift/receipt and cleanup tests must falsify the previous behavior. |
| Relay credential lifetime | The credential port preserves the existing zeroizing, redacted token type. Obtain credentials only for actual page requests and release the request-scoped copy before persistence or idle watching; do not keep an ordinary String across a renewal cycle. Test token rotation across requests/wake-up and no token acquisition while idle. |
| Relay inbound allocation | A shared bounded decoder covers success and body-bearing refusal responses. WebSocket frame/message limits derive from the accepted changed notification and RFC control-frame bound before allocation/assembly. Test oversized chunked 409/410, oversized/fragmented watch messages, and normal changed/ping behavior without weakening the HTTPS-only production constructor. |

The Boat admission/receipt design is being reviewed before its implementation.
No source or test assertion is relaxed to obtain a green CI result. Cloudflare
Free and the deployed service stay unchanged. Known pane-root issue #1184 and
local audit-retention follow-up #1185 remain separately tracked.

### Boat admission design resolution

Provider documentation defines `credentialProfileId: null` as the sandbox owner's
default profile, and `proxyAiCredentials` as applicable only when safe-for-third-
parties is enabled ([credential profiles](https://docs.boat.dev/ai-credentials.md#environments),
[environment access](https://docs.boat.dev/environments/access.md#ai-credentials)).
The existing intentionally credential-bearing agent posture therefore requires
explicit null/default and false/proxy; absent values and named profiles refuse.
The [published v1 schema](https://docs.boat.dev/openapi/boat-v1.yaml) defines
immutable environment versions and the VM's frozen environment/version receipt.

Create performs admission, then reads the concrete VM and rechecks the same
provider environment identity before publishing Assigned. An observed mismatch
publishes Refused with the actual target before cleanup. Reconnect repeats
admission and receipt verification before resume and again before SDK open.
A later reconnect refusal needs `Provisioning -> Assigned -> Refused` (three
records); the design review's two-record proposal only covered create-time
refusals. Refused is terminal; old receipts are read only as Unverified and never
upgraded, rewritten or executed. All legal histories retain their original target.
Failed storage/audit and uncertain cleanup are reported together; provider
immutability remains a trust assumption, not a claim of atomic provider-side
configuration selection or physical erasure.

Recovery distinguishes a disposable new allocation from a saved workspace.
A reconnect admission refusal must preserve existing VM data: record the refusal
and retain the target, never invoke automatic deletion. Only a failed allocation
in the current admitted creation task requests rollback. Evidence must distinguish
retention from unconfirmed/confirmed cleanup; a repeated refusal returns the saved
target and disposition without replaying cleanup. A complete bounded create body
with a valid VM ID retains that ID even if another typed field is malformed.

The provider's v1 create contract says `ready` is an idempotent replay. Its
retained target cannot be treated as disposable, including after receipt-save
failure or refusal at the first connection. Only a valid `sandbox.created`
acknowledgement in `provisioning` selects rollback; an unknown acknowledgement
retains its named target without granting authority. Receipt/audit evidence
carries that disposition. Raw personal-scope API metadata also confirmed that
environment `access` is a ResourceAccess object and `effective` contains the four
computed credential flags; the fixture pins both, separately from VM string access.


## Pending-unlock ownership hardening

An admitted derivation reserves its connection identity before audit or repository
work. A lock from another connection is refused while that reservation exists;
only the owner may fence its pending publication. The reservation is released on
success, typed refusal, audit failure or unwind while the state mutex remains
usable. A panic that poisons the state leaves the vault explicitly unavailable.
The bounded derivation permit
still prevents a second KDF from starting. This is connection-lifecycle validity,
not a second authorization policy; Cedar still owns control admission.

| Ordering | Required result and regression |
| --- | --- |
| Foreign lock while owner derives | SessionOwned, unchanged generation; owner's verified key can publish |
| Owner lock while owner derives | Generation advances; pending publication returns Locked |
| Owner connection closes while deriving | No publication; reservation releases when derivation settles |
| Audit or repository rejects opening | Reservation releases; another live connection can attempt unlock |
| Foreign lock after owner publishes | Existing SessionOwned refusal; retained key remains available |
| Derivation scratch allocation drops | Owned Argon2 block allocation zeroizes; fixed KDF profile and existing ciphertext remain readable |

The current encrypted format still decrypts its whole map; no format migration,
new key hierarchy, recovery enrollment, audit freshness anchor or process
isolation is introduced by these admission and allocation changes.


## Compatible local security hardening

The new setup/change rule is distinct from bounded legacy unlock parsing. It
requires fifteen original trimmed Unicode characters, checks a licensed public
common-password snapshot and periodic repeated text through borrowed comparisons,
and keeps original input bytes for cryptography. It does not estimate guaranteed
entropy or send input to a service. Existing twelve-character vaults remain usable.

| Setup/unlock ordering | Required behavior |
| --- | --- |
| New setup/change is short, common or repeated | Typed policy refusal before KDF/file mutation |
| Unicode case mapping would expand length | Count original characters; do not inflate strength |
| Previously accepted weak vault unlock | Original input goes through existing KDF; new strength check is absent |
| UI new setup vs existing unlock | Consume separate published floors; backend owns final strength decision |

Failed attempts belong to the authenticated principal/credential tuple, not the
connection lease. Keep one global KDF permit, 1,024 compact caller slots and at
most 512 retained identity bytes per slot. Unknown callers at capacity receive
Capacity; active penalties and verified-controller slots are not evicted. This
protects known controllers but cannot promise unlimited new-identity admission.
Restart clears budgets. Enough separately issued credentials can temporarily
exclude an untracked controller, an explicit bounded-resource tradeoff.

| Caller event/order | Required behavior |
| --- | --- |
| Caller A fails five times | A cools down; B's correct input remains eligible |
| A reconnects under same authenticated tuple | Retain A's partial failures/cooldown |
| Different credential under same principal | Independent device/controller budget |
| A succeeds | Reset only A; preserve B's penalty |
| Active KDF or caller table saturation | Busy or Capacity before further KDF; no penalty eviction |
| Quiet unverified caller for full cooldown | Retire slot; retained successful-controller slot remains |
| Wrong phrase followed by audit failure | Keep failure accounting; reconnect cannot shed it |
| Monotonic clock saturates | Fail closed without overflow |

Linux process-local protection is composed before dispatch, runtime or key
loading for every nessa invocation, including the native passphrase bridge.
Read/set/verify failures refuse dispatch. The gateway log is bounded before the
refusal path, preserving startup-failure behavior. Native tests change only a
disposable child's limits/dumpability and verify parent state stays unchanged.
These controls do not establish filesystem isolation, locked memory, protection
from root/already-attached tracing or confidentiality of arbitrary exec children.
Other platforms retain their independent OS/signing safeguards.

| Linux startup event | Required behavior |
| --- | --- |
| Core limit or dumpability cannot be read/set | Secret-free failure and no command dispatch |
| Set reports success but effective state differs | Refuse; no fake protection receipt |
| Both effective protections confirmed | Proceed to parse/runtime/storage |
| Protection fails during supervisor restart loop | Bound gateway log before reporting failure |

## Ordinary passphrase change (same format)

An independently reviewed bounded design seals after change admission instead
of publishing a replacement live key. The sole derivation permit spans terminal
audit. Intent audit precedes admission and releases the state mutex so an owner
lock can fence the change while delivery is blocked. Lease liveness, captured
generation and live ownership are rechecked afterward. Taking the old key out of
shared state and advancing its generation is the admission/seal point. Consumer work cannot read through
that retired generation. Only an already admitted operation keeps its old key
until repository work settles.

| Change ordering/outcome | Required behavior |
| --- | --- |
| Weak input, foreign lease, locked vault, occupied KDF | Refuse before sealing/file effects |
| Intent audit blocks, then owner closes or locks | Recheck liveness/generation before admitting replacement |
| Change admitted | Seal, advance generation, retire GitHub cache/code ownership |
| Preparation/temp verification fails | Original file unchanged; remain sealed; report Unchanged |
| Temp verifies all entries, replacement and durability confirm | Report Committed; remain sealed |
| Replacement/receipt uncertain | Report Uncertain; preserve data; no automatic rollback/replay |
| Terminal audit fails after confirmed commit | Keep Committed plus independent audit failure |
| Caller disconnects after admission | Admitted blocking IO may finish; do not promise cancellation |
| Repository/audit panics | Stay sealed; retain uncertainty or actual commitment; recovery can explicitly unlock |
| Native/SDK timeout or reply is lost after dispatch | Change-not-confirmed, never generic success or automatic replay |
| Valid unsolicited notices exhaust the existing response budget | Ordinary commands keep Correlation; passphrase change reports Change-not-confirmed and retires the connection |
| UI gets successful Locked result | Separate change flow reports completion; protected-access ensure does not resolve |

The adapter holds the existing shared file lock, reloads current entries, derives
with a fresh salt and nonce, writes/syncs private temporary ciphertext, rereads and
decrypts it, compares the complete entry map, then atomically replaces and checks
the destination. Old and new allocations use erasing owners. A source copy held
with its old passphrase remains decryptable; this is not external token rotation,
recovery, MFA or rollback resistance.


## Change-dialog foreground ownership

The browser qualification found that background protected-use/focus work could
open an ordinary unlock dialog over change recovery. The provider owns one
foreground change-requester lease; while held, competing ensure requests resolve
false without starting or queuing another dialog. Backend authorization is
unchanged. The change control acquires only after an initial successful ensure,
and captures immutable mounted lifetime/opening identities across that await.

| UI ordering | Required behavior and evidence |
| --- | --- |
| Background ensure/focus during form/busy/finished change | Preserve foreground dialog; no queued prompt or mutation replay |
| Acquisition races a nonbusy pending status read | Cancel that request; its late result cannot open a dialog |
| Normal unlock submit is busy | Refuse foreground takeover |
| Explicit Unlock | Release change ownership, then request normal unlock |
| Close/unmount/source replacement | Release only owned lease; ignore late command/view completion |
| Old ensure resolves across source replacement | Immutable lifetime/opening check refuses stale acquisition and cleanup |
| StrictMode replay or stale owner release | Current owner remains correct; no invisible suppression |

Mounted regressions and the real Chromium/WebKit lost-reply flow enforce these
orderings. The source-replacement and protected-use races have deliberate failing
revert probes. The conversation stress passphrases step drives Settings changes,
observes Locked, explicitly unlocks, restores its disposable phrase and sends a
conversation reply; counts default1 and raised3 retain normal background/follower
load. Explicit selected runs retain all knobs/deadlines/step identities and label
their scope. They do not qualify unselected steps or waive the full plan's Swift
phone-verifier prerequisite.
