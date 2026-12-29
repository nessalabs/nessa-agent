# Nessa Cloud: signing in, encrypted webhooks and the list of devices

Issues: `#2063`, `#2071`, `#2111`. Feature rules: `design/features/desktop/nessa-cloud-sign-in.md`, `design/features/gateway/cloud-client.md`, `design/features/gateway/nessa-cloud-webhooks.md`, `design/features/gateway/nessa-cloud-devices.md`. Decision: [ADR 2111](../adr/todo/2111-account-introduced-phone-pairing.md).

## Ownership

1. **Defaults (`protocol/defaults/nessa-cloud.json`, parsed only by `nessa_protocol::nessa_cloud::defaults`):** Single owner of the released `webUrl` (the website, with the sign-in page at `/device`), `serviceUrl` (the service that every signed call goes to, the list of devices and webhooks included), `pagesUrl` (Nessa pages, `https://nessa.page`), and the pinned Ed25519 `issuerPublicKey` (the key the website signs forwarded GitHub webhooks with). The gateway's `NessaCloudConfig` and the phone's native client both delegate to that parser, which refuses a name it doesn't know. Composition may point `NESSA_CLOUD_APP` at a test configuration file; `http://` is admitted only on loopback hosts.
2. **This device (`nessa-cloud.device` in the vault, `VaultDeviceIdentities`):** One device id and two key pairs, for signing and for sealing, made on first use and kept while the vault lives.
3. **Encrypted storage (`nessa_vault`):** `VaultSignIns` alone reads and writes `nessa-cloud.sign-ins`: the sign-in in use and those still to be ended, as `domain::KeptSignIns`, in one entry so that one write changes both. Every read and write names the unlock it belongs to, and a locked vault is `StoreError::Locked`. `VaultCloudWebhooksStore` alone reads and writes `nessa-cloud.webhook-inbox.<hash>`: each account that made webhook addresses on this computer has one of its own, named by a hash of the account id, so signing in to another account loses nothing. No token, key or webhook secret crosses the window's socket, except a new webhook's `signingSecret`, once.
4. **Webhooks (`nessa_cloud::webhooks`):** `NessaCloudWebhooks` is the only one that takes webhooks. It asks Nessa Cloud's inbox through `nessa-cloud-client`, opens each webhook with this device's sealing secret (`nessa-cloud-sealing`), checks the sender's signature, saves the chat it is for, admits one turn through `ResumeSession` and `EventBinding::admit`, saves its place, and only then confirms. One vault entry for each account, `nessa-cloud.webhook-inbox.<hash>`, holds the addresses, their signing secrets, the place and what was set aside; its addresses and set-aside webhooks are kept small enough for the vault's limit for one entry (`domain/weight.rs`).
5. **Audit (`<namespace>/conversations/audit/nessa-cloud`):** Durable private JSON files per operation event; writing the same one again succeeds and keeps the first (`connect-requested`, `connected`, `connect-ended`, `connect-cancelled`, `disconnect-requested`, `disconnected`, `disconnect-failed`, `hook-create-requested`, `hook-created`, `hook-create-failed`, `hook-secret-given`, `hook-secret-not-saved`, `hook-deliveries-missed`, `hook-dead-letter-dismissed`, `hook-dead-letter-not-dismissed`, `hook-revoke-requested`, `hook-revoked`, `hook-gone-from-cloud`, `hook-revoke-failed`, `hook-delivery-admitted`, `hook-delivery-dead-lettered`, `phone-introduced`, `phone-introduction-refused`, `directory-listed`, `directory-list-failed`, `signed-out-by-nessa-cloud`).
6. **Desktop UI (`src/desktop/settings`):** `nessaCloudGateway` and `nessaCloudWebhooksGateway` map `@nessa/client` types and refusal codes via total tables; `NessaCloudRow` / `NessaCloudSignInDialog` own account enrollment and `WebhooksTab` / `WebhookCreateDialog` own `Settings › Connections › Webhooks`.
7. **List of devices (`nessa_cloud::directory`):** Nessa Cloud owns the list; it is the list of sign-ins. `NessaCloudDirectory` keeps this computer's own row true: its name, and with linking on and a relay served also where it is reached, signed with the device's key. While signed in with linking off it first asks the owner of that setting, `ConfigLinking`, to turn it on, which does so only when nobody chose (NDEV-077). It keeps nothing itself, reads the row before it writes, and has its answer in `cloud.getStatus` as `directory` while connected. The end of a sign-in takes the row with it.
8. **Phone introduction verification (`nessa_cloud::infrastructure::phone_introduction`):** `CloudIntroductionVerifier` is the only implementation of the device-pairing `IntroductionVerifier` port. A phone sends `IntroduceDevice` and no token. In order the verifier checks the name and the platform, that the account it names is the one signed in here, the account's device list as Nessa Cloud gives it now (through the directory's `AccountDevices` port, at most 12 seconds, read for each introduction and never a kept copy, one read at a time with two seconds between them), the time (`<= 300 s` from the time at Nessa Cloud, known once the list was read), that the list holds this device with this sign-in as a phone, and last the signature by the key the list names over `nessa_cloud_sealing::introduction_statement` (this gateway's `K`, the TLS-proved `D`, the attempt, `issuedAtSeconds`, the name and the platform). `phoneKey` is that signing key and the digest is the statement's. Signed out, another account or no such row answer `notThisAccount`; signature, time, name, platform and a row that isn't a phone answer `invalid`; a locked vault, a store error or a list that can't be read answers `unavailable`. `CloudIntroductionAudit` writes `phone-introduced` (invitation, short fingerprint) or `phone-introduction-refused` (cause) with caller `device:<hex D>` / `native-pairing`.
9. **Account-introduced records (`nessa_auth` pairing registry):** The registry is the single owner of introduced records (`PairingRecord::new_account_introduced`, event `Introduce`) and of their caps through `admit_introduction` (4 open introductions, a 10 minute cool-down after a decline, idempotent on `(A_p, D)`, refused when the gateway serves more than one person). `nessa-device-pairing`'s `IntroducePhone` is the only caller; it runs on native TLS before any product access and announces introductions changed, which the product socket turns into `pairings.waitingChanged` for sessions admitted to `pairings.list`. Approval, denial, staging and activation are the existing owners ([device pairing](auth/device-pairing.md)).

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

## Webhooks

The states and their order are in [Taking webhooks from Nessa Cloud](../state/services/gateway/webhook-hand-over.md) and [Starting a webhook's turn](../state/services/gateway/webhook-turn.md); the rules are in [the feature plan](../../design/features/gateway/nessa-cloud-webhooks.md).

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
| Native TLS connection (direct or relay), first envelope | `IntroduceDevice(wire)` | Introductions not bound (no Nessa Cloud composition) | Answers `unavailable`; no record, no audit |
| Native TLS connection over the tunnel | `IntroduceDevice(wire)` | Tunnel admits only `OpenProduct` | Refused at the connection |
| Native TLS connection | `IntroduceDevice(wire)` | Verifier refuses | Audits `phone-introduction-refused{cause}`, answers the cause; no record |
| Native TLS connection | `IntroduceDevice(wire)` | Verified; `admit_introduction` refuses (`busy`, `recentlyDeclined`, `unavailable`) | Audits `phone-introduction-refused{cause}`, answers the cause |
| Native TLS connection | `IntroduceDevice(wire)` | Verified; admitted; `phone-introduced` audited before the record is written; admitted again under the mutation lock | Commits the Claimed record for the proved `D`, bumps introductions changed, answers the record's status (`Claimed`) |
| Native TLS connection | `IntroduceDevice(wire)` | Verified; admitted; `phone-introduced` audit fails | Commits nothing and answers `unavailable`; a retry is decided afresh |
| Native TLS connection | `IntroduceDevice(wire)` | Verified; `phone-introduced` audited, then the same `(A_p, D)` committed meanwhile (two identical asks at once) | Commits nothing and answers the committed record's status; its `phone-introduced` names an invitation that is never committed (readers pair audits with records by invitation id) |
| Native TLS connection | `IntroduceDevice(wire)` | Verified; `phone-introduced` audited, then the second `admit_introduction` refuses (`busy`, `recentlyDeclined`, `unavailable`) | Commits nothing, answers that cause and audits `phone-introduction-refused{cause}` |
| Native TLS connection | `IntroduceDevice(wire)` | Verified; `phone-introduced` audited, then the invitation expired or the write fails | Commits nothing, answers `unavailable` and audits `phone-introduction-refused{unavailable}`, so the evidence shows the introduction did not commit |
| Native TLS connection | `IntroduceDevice(wire)` | Verified; record for the same `(A_p, D)` exists | Answers its current status; no audit, no new transition |
| Introduced record `Claimed` | `pairings.approve` / `pairings.deny` | Existing owners | Bumps introductions changed; product sockets admitted to `pairings.list` receive `pairings.waitingChanged` |
| Introduced record `Claimed` | This computer's Nessa Cloud sign-in ends | `CloudIntroductionVerifier`, told by `NessaCloudConnections` | Ends it `SignedOut` and bumps introductions changed ([order](../state/services/gateway/introduced-phone-sign-out.md)) |
| Introduced record `Claimed` | Expiry passes | No announcement on the changed signal | Each `pairings.waitingChanged` forwarder also wakes at the earliest open `expiresAt` (at least 1 second ahead) and sends a fresh snapshot |
| `pairings.waitingChanged` forwarder | Snapshot read fails | Registry busy, stale revision or unavailable, an owner authorization that could not be evaluated (`AccessError::Unavailable` / `StaleRevision`), or an admission answered `busy` | Reads again after 1, 2, 4, 8, 16 then 30 seconds for failures in a row, or on the next change; a good read starts again from 1 second; the stream goes on |
| `pairings.waitingChanged` forwarder | Snapshot read refused | Policy refuses the session or owner authorization, the credential is revoked, expired, mismatched or unsupported, the membership is inactive, the runtime is shutting down, or admission answers `not_signed_in` because Cedar or the session store could not answer (#2295) | Stops; the session hears no more snapshots |
| `pairings.waitingChanged` forwarder | Connection closes | Send fails or the changed signal ends | Stops |

