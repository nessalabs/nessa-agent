# Nessa Cloud: signing in, encrypted webhooks and the list of devices

Issues: `#2063`, `#2071`, `#2111`. Feature rules: `design/features/desktop/nessa-cloud-sign-in.md`, `design/features/gateway/cloud-client.md`, `design/features/gateway/nessa-cloud-webhooks.md`, `design/features/gateway/nessa-cloud-devices.md`. Decision: [ADR 2111](../adr/todo/2111-account-introduced-phone-pairing.md).

## Ownership

1. **Defaults (`protocol/defaults/nessa-cloud.json`, parsed only by `nessa_protocol::nessa_cloud::defaults`):** Single owner of the released `webUrl` (the website, with the sign-in page at `/device`), `serviceUrl` (the service that every signed call goes to), `hooksUrl` (`https://eu1.hooks.nessalabs.ai`), `devicesUrl` (the account device directory Worker, `https://devices.nessa.page`; `nessalabs.ai` is on Vercel DNS, so the Worker runs on `workers.dev` and the owner confirms the exact subdomain before release), `pagesUrl` (Nessa pages, `https://nessa.page`), and pinned Ed25519 `issuerPublicKey`. The gateway's `NessaCloudConfig` and the phone's native client both delegate to that parser. Composition may point `NESSA_CLOUD_APP` at a test configuration file; `http://` is admitted only on loopback hosts.
2. **Gateway identity (`<namespace>/nessa-cloud/gateway-key`):** Solely owned by `nessa_cloud::infrastructure::CloudGatewayIdentity`: a dedicated 32-byte Ed25519 seed created private (`0600`) on demand, independent of whether Native device pairing is enabled. Signs both control-plane HTTP requests (`nessa-hooks-req-v1\0`) and binary WebSocket stream challenges (`nessa-hooks-ws-v1\0`).
3. **This device (`nessa-cloud.device` in the vault, `VaultDeviceIdentities`):** One device id and two key pairs, for signing and for sealing, made on first use and kept while the vault lives. The phone's introduction still checks tokens under `issuerPublicKey`.
4. **Encrypted storage (`nessa_vault`):** `VaultSignIns` alone reads and writes `nessa-cloud.sign-ins`: the sign-in in use and those still to be ended, as `domain::KeptSignIns`, in one entry so that one write changes both. Every read and write names the unlock it belongs to, and a locked vault is `StoreError::Locked`. `nessa-cloud.inbox-keys` and `nessa-cloud.webhooks` belong to webhooks. No token, key or webhook secret crosses the window's socket, except a new webhook's `signingSecret`, once.
5. **HPKE inbox decryption & webhook verification (`nessa_cloud::webhooks::infrastructure`):** Opens RFC 9180 Base mode (`DHKEM(X25519, HKDF-SHA256)` + `HKDF-SHA256` + `ChaCha20Poly1305`, `info = b"nessa-hooks-hpke-v1"`, canonical AAD `nessa-hooks-v1`) across current and `N-1` X25519 inbox keys (`key_id = SHA-256(inbox_pk)[..8]`), strips PADME padding, decompresses bounded `zstd` (`<= 2 MiB + 36 KiB`), verifies provider HMAC headers in constant time while rejecting duplicate signature headers, extracts deterministic `<= 16 KiB` turn summaries, enforces per-hook turn budgets (`10` per `15m`, `20` wake burst), and admits turns exclusively through `nessa_auth::application::session::ResumeSession` + `external_events::application::EventBinding::admit`.
6. **Audit (`<namespace>/conversations/audit/nessa-cloud`):** Durable private JSON files per operation event (`connect-requested`, `connected`, `connect-ended`, `connect-cancelled`, `disconnect-requested`, `disconnected`, `disconnect-failed`, `hook-create-requested`, `hook-created`, `hook-create-failed`, `hook-revoke-requested`, `hook-revoked`, `hook-revoke-failed`, `hook-delivery-admitted`, `hook-delivery-dead-lettered`, `phone-introduced`, `phone-introduction-refused`, `directory-listed`, `directory-list-failed`, `signed-out-by-nessa-cloud`).
7. **Desktop UI (`src/desktop/settings`):** `nessaCloudGateway` and `nessaCloudWebhooksGateway` map `@nessa/client` types and refusal codes via total tables; `NessaCloudRow` / `NessaCloudSignInDialog` own account enrollment and `WebhooksTab` / `WebhookCreateDialog` own `Settings › Connections › Webhooks`.
8. **List of devices (`nessa_cloud::directory`):** Nessa Cloud owns the list; it is the list of sign-ins. `NessaCloudDirectory` keeps this computer's own row true: its name, and with linking on and a relay served also where it is reached, signed with the device's key. It keeps nothing itself, reads the row before it writes, and has its answer in `nessaCloud.status` as `directory` while connected. The end of a sign-in takes the row with it.
9. **Phone introduction verification (`nessa_cloud::infrastructure::phone_introduction`):** `CloudIntroductionVerifier` is the only implementation of the device-pairing `IntroductionVerifier` port. In order it checks the phone token under `issuerPublicKey`, its expiry, that it names the introducing `A_p`, the `A_p` signature over the introduction message (this gateway's `K`, the TLS-proved `D`, the attempt, `issuedAt`, the token, the name and the platform), the clock skew (`<= 300 s`), the device name and platform, and last that the token's account is the connected account. Token, expiry, signed-out and other-account failures answer `notThisAccount`; key, signature, skew, name and platform failures answer `invalid`; a locked vault or store error answers `unavailable`. `CloudIntroductionAudit` writes `phone-introduced` (invitation, short fingerprint) or `phone-introduction-refused` (cause) with caller `device:<hex D>` / `native-pairing`.
10. **Account-introduced records (`nessa_auth` pairing registry):** The registry is the single owner of introduced records (`PairingRecord::new_account_introduced`, event `Introduce`) and of their caps through `admit_introduction` (4 open introductions, a 10 minute cool-down after a decline, idempotent on `(A_p, D)`, refused when the gateway serves more than one person). `nessa-device-pairing`'s `IntroducePhone` is the only caller; it runs on native TLS before any product access and announces introductions changed, which the product socket turns into `pairing.waiting` for sessions admitted to `pairing.pending`. Approval, denial, staging and activation are the existing owners ([device pairing](auth/device-pairing.md)).

## Signing in and out

The states and their order are on one page with its model: [Sign in to Nessa
Cloud, and out of it](../state/services/gateway/cloud-sign-in.md). What the code
adds to it (Gate 15):

| When | What the gateway does |
| --- | --- |
| A sign-in starts, ends or is cancelled, or somebody signs out | The record is written before it is told. A start or a sign-out that can't be recorded doesn't happen. |
| Another sign-in starts while one waits | The one that waits is cancelled and recorded first. |
| The vault locks, or is unlocked again, while a sign-in waits | The attempt ends as `vault_locked`, and nothing is written into the new unlock. |
| The answer names another `state` | The browser is told it failed, and the attempt goes on. |
| The answer is a refusal, or doesn't open with this attempt's own key | The attempt ends as `denied` or `rejected`. |
| The new sign-in replaces one | Those who work under the old one are told that it ends. Then one write puts the new one in use and the old one on the list of those to end. |
| It is in use, but `connected` can't be recorded | The one before comes back into use, if it wasn't ended meanwhile, and the new one goes on the list. |
| Somebody signs out | `CloudConnectionWatcher::connection_ends` first, then every `CloudDeparture`, then the write, then `connection_changed`, also when one of them fails or the caller goes away. |
| Nessa Cloud refuses the token in use | The same end, recorded as `signed-out-by-nessa-cloud`, without anything left to end there. |

## Encrypted webhooks state and ordering table (Gate 15)

| State | Event | Guard / Check | Transition & Side Effects |
| --- | --- | --- | --- |
| Any | `create_hook(caller, label, provider, conversation_id)` | Vault unlocked (`g`), Nessa Cloud connected with non-expired `hooksAdmissionToken`, caller authorized for `conversation.write` on live `conversation_id`, `hooks.len() < MAX_CLOUD_HOOKS` (`100`), `HookCreateRequested` audited, same `(g, user_id, hooks_url)` re-verified after remote registration | Loads or creates X25519 inbox keypair (rotating `current -> previous` when older than 30 days), signs `POST /v1/hooks`, generates 32-byte random secret (64-char ASCII hex HMAC key), saves hook in `nessa-cloud.webhooks` (`g`), audits `HookCreated` (rolling back vault + best-effort remote `DELETE` if audit or owner check fails), ensures stream worker running, returns `{ hook, signingSecret }` once |
| `Connected` | `revoke_hook(caller, hook_id)` | Vault unlocked (`g`), hook exists in `nessa-cloud.webhooks`, `HookRevokeRequested` audited, same `(g, user_id, hooks_url)` re-verified after remote `DELETE` | Calls signed `DELETE /v1/hooks/{hook_id}` (`200`, `204`, or `404` accepted so stale remote state cannot strand local revocation), removes hook in `g`, stops stream worker if `hooks.is_empty()`, audits `HookRevoked` (does not resurrect the irreversibly deleted remote hook locally if `HookRevoked` audit fails, while returning `AuditUnavailable`) |
| Stream `Idle` | Vault unlocked + Cloud connected + `!hooks.is_empty()` | Supervisor check on startup, `create_hook`, `list_hooks`, or `CloudConnectionWatcher` post-sign-in reconciliation | Transitions stream to `Connecting`, dials `wss://.../v1/inbox/stream`, receives `0x01` 32B challenge, replies `0x02` signed `nessa-hooks-ws-v1\0 || gateway_key || challenge` + persisted `after_seq`, re-verifies `(g, user_id, hooks_url)`, transitions to `Live` |
| Stream `Connecting` / `Live` | Vault locks, generation rotates, Cloud disconnects, account/endpoint switches, or last hook revoked | Supervisor or delivery loop sees `(g, user_id, hooks_url)` changed/absent or `hooks.is_empty()` | Drops/reconnects or aborts WebSocket task immediately, transitioning stream to `Idle` when disconnected or empty (zero background network traffic) |
| Stream `Live` | `0x03` delivery (`seq <= after_seq`) | Duplicate replay already past durable cursor | Immediately includes `seq` in `0x04` selective ACK without re-dispatching |
| Stream `Live` | `0x03` delivery (`seq > after_seq`), valid HPKE + HMAC + within turn budget + target conversation admits turn | `ResumeSession` + `EventBinding::admit` returns `Ok(Admission)` and `HookDeliveryAdmitted` audit + vault save succeed | Audits `HookDeliveryAdmitted`, updates hook `lastDeliveredAt` / budget window & advances contiguous `after_seq` in `nessa-cloud.webhooks` (`g`), sends `0x04` ACK for `seq` |
| Stream `Live` | `0x03` delivery fails permanently (unknown hook/key_id, HPKE/PADME/zstd invalid, bad/duplicate signature, budget exceeded, creator credential revoked/denied, conversation missing/deleted) | Deterministic/permanent rejection while vault unlocked (`g`) and `HookDeliveryDeadLettered` audit + vault save succeed | Audits `HookDeliveryDeadLettered`, appends bounded `DeadLetterEntry` (`MAX_CLOUD_DEAD_LETTERS = 64`, ring-evicting oldest), advances contiguous `after_seq` in `g`, sends `0x04` ACK for `seq` so poison messages never block other hooks |
| Stream `Live` | `0x03` delivery hits transient local failure (vault locked mid-delivery, key/state store I/O error, command storage I/O error, or durable audit unavailable) | Non-permanent local failure | Does **not** ACK `seq`; disconnects/pauses stream so `nessa-hooks` replays `seq` once unlocked/healthy (`EventBinding::admit` is idempotent on `(hook_id, event_id)`) |
| Stream `Connecting` / `Live` | Socket EOF or transport error while hooks remain active | Vault still unlocked & Cloud connected & `!hooks.is_empty()` | Transitions to `Reconnecting`, waits exponential backoff (`1s..30s`) via `nessa_timer::clock::sleep`, reconnects from durable `after_seq` |

## Device list ordering table (Gate 15)

`reconcile` runs at startup, on every `CloudConnectionWatcher` change and every 60 seconds, one at a time. Linking and relay changes restart the gateway, so the startup covers them.

| State | Guard | What happens |
| --- | --- | --- |
| Any | Signed out, or the vault is locked | No request; `NotListed(pending)` |
| Any | Same sign-in, same name and address, and less than 24 hours since it was said, or 10 minutes since it failed | No request |
| Any | Otherwise | Reads the account's list |
| Read | The own row says it all, with this device's signature | `Listed`, or `NotListed(linkingOff / noRelay)`; recorded only when the last try failed |
| Read | It says something else | Writes the row over the revision it read, with a higher sequence |
| Written | `changed` | Reads and writes once more |
| Written | Accepted | `directory-listed{revision}` audited; if that fails, `NotListed(failed)` |
| Any | The call failed | `directory-list-failed{cause}` audited; `NotListed(failed)` |
| Any | The sign-in ended meanwhile | Nothing recorded; the next sign-in starts over |

## Phone introduction ordering table (Gate 15)

| State | Event | Guard / Check | Transition & Side Effects |
| --- | --- | --- | --- |
| Native TLS connection (direct or relay), first envelope | `Introduce(wire)` | Introductions not bound (no Nessa Cloud composition) | Answers `unavailable`; no record, no audit |
| Native TLS connection over the tunnel | `Introduce(wire)` | Tunnel admits only `OpenProduct` | Refused at the connection |
| Native TLS connection | `Introduce(wire)` | Verifier refuses | Audits `phone-introduction-refused{cause}`, answers the cause; no record |
| Native TLS connection | `Introduce(wire)` | Verified; `admit_introduction` refuses (`busy`, `recentlyDeclined`, `unavailable`) | Audits `phone-introduction-refused{cause}`, answers the cause |
| Native TLS connection | `Introduce(wire)` | Verified; admitted; `phone-introduced` audited before the record is written; admitted again under the mutation lock | Commits the Claimed record for the proved `D`, bumps introductions changed, answers the record's status (`Claimed`) |
| Native TLS connection | `Introduce(wire)` | Verified; admitted; `phone-introduced` audit fails | Commits nothing and answers `unavailable`; a retry is decided afresh |
| Native TLS connection | `Introduce(wire)` | Verified; `phone-introduced` audited, then the same `(A_p, D)` committed meanwhile (two identical asks at once) | Commits nothing and answers the committed record's status; its `phone-introduced` names an invitation that is never committed (readers pair audits with records by invitation id) |
| Native TLS connection | `Introduce(wire)` | Verified; `phone-introduced` audited, then the second `admit_introduction` refuses (`busy`, `recentlyDeclined`, `unavailable`) | Commits nothing, answers that cause and audits `phone-introduction-refused{cause}` |
| Native TLS connection | `Introduce(wire)` | Verified; `phone-introduced` audited, then the invitation expired or the write fails | Commits nothing, answers `unavailable` and audits `phone-introduction-refused{unavailable}`, so the evidence shows the introduction did not commit |
| Native TLS connection | `Introduce(wire)` | Verified; record for the same `(A_p, D)` exists | Answers its current status; no audit, no new transition |
| Introduced record `Claimed` | `pairing.approve` / `pairing.deny` | Existing owners | Bumps introductions changed; product sockets admitted to `pairing.pending` receive `pairing.waiting` |
| Introduced record `Claimed` | Expiry passes | No announcement on the changed signal | Each `pairing.waiting` forwarder also wakes at the earliest open `expiresAt` (at least 1 second ahead) and sends a fresh snapshot |
| `pairing.waiting` forwarder | Snapshot read fails | Registry busy, stale revision or unavailable, an owner authorization that could not be evaluated (`AccessError::Unavailable` / `StaleRevision`), or an admission answered `temporarily_unavailable` | Reads again after 1, 2, 4, 8, 16 then 30 seconds for failures in a row, or on the next change; a good read starts again from 1 second; the stream goes on |
| `pairing.waiting` forwarder | Snapshot read refused | Policy refuses the session or owner authorization, the credential is revoked, expired, mismatched or unsupported, the membership is inactive, the runtime is shutting down, or admission answers `unauthorized` because Cedar or the session store could not answer (#2295) | Stops; the session hears no more snapshots |
| `pairing.waiting` forwarder | Connection closes | Send fails or the changed signal ends | Stops |

