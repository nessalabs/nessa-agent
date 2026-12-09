# Nessa Cloud account enrollment

Issue: `#2063`. Feature rules: `design/features/desktop/nessa-cloud-sign-in.md`.

## Ownership

1. **Defaults (`protocol/defaults/nessa-cloud.json`):** Single owner of the released `webUrl` (`https://cloud.nessalabs.ai`), `hooksUrl` (`https://eu1.hooks.nessalabs.ai`), and pinned Ed25519 `issuerPublicKey`. Composition may point `NESSA_CLOUD_APP` at a test configuration file; `http://` is admitted only on loopback hosts.
2. **Gateway identity (`<namespace>/nessa-cloud/gateway-key`):** Dedicated 32-byte Ed25519 seed created private (`0600`) on demand, independent of whether Native device pairing is enabled.
3. **Admission verification (`nessa_cloud::domain`):** Verifies the Ed25519 signature over `b"nessa-hooks-admission-v1\0" || payload_bytes` under `issuerPublicKey`, checks `claims.gateway_key == this_gateway_public_key`, checks `claims.exp > now_seconds`, and requires exact agreement between signed claims (`user_id`, `tier`, `exp`) and outer callback metadata (`userId`, `tier`, `expiresAt`, `hooksUrl`).
4. **Encrypted storage (`nessa_vault`, entry `nessa-cloud.account`):** Generation-fenced reads, writes, and deletes through `Vault::unlocked_generation`, `read_in`, `write_in`, and `delete_in`. Tokens never cross the product WebSocket.
5. **Audit (`<namespace>/conversations/audit/nessa-cloud`):** Durable private JSON files per operation event (`connect-requested`, `connected`, `connect-ended`, `connect-cancelled`, `disconnect-requested`, `disconnected`, `disconnect-failed`).
6. **Desktop UI (`src/desktop/settings`):** `NessaCloudRow` and `NessaCloudSignInDialog` present Google, Apple, GitHub, and email sign-in choices in a native Nessa dialog and open the gateway's enrollment URL in the external browser via `openInBrowser`.

## Sign-in state and ordering table (Gate 15)

| State | Event | Guard / Check | Transition & Side Effects |
| --- | --- | --- | --- |
| `Idle` / `Failed(_)` | `start_sign_in(caller, provider)` | Vault unlocked (`generation = Some(g)`), `ConnectRequested` audited, loopback callback opened, `access.generation() == Some(g)` after await | `Waiting { id, generation: g, state_nonce, url, provider }`; spawns bounded wait task |
| `Waiting(a)` (`!a.saving`) | `start_sign_in(caller2, provider2)` | Same as above | Aborts `a.task`, audits `ConnectCancelled { by: caller2 }` on `a.operation_id`, transitions to `Waiting(b)` |
| `Waiting(a)` (`!a.saving`) | `cancel_sign_in(caller2)` | Vault unlocked | Aborts `a.task`, transitions to `Idle`, audits `ConnectCancelled { by: caller2 }` on `a.operation_id` |
| `Waiting(a)` (`a.saving`) | `cancel_sign_in(_)` | Commit barrier passed | No-op; save completes and determines final state |
| `Waiting(a)` | Callback with `query.state != a.state_nonce` | Mismatched state | Answers browser `CallbackPage::Failed`; stays `Waiting(a)` |
| `Waiting(a)` | Callback with `error=access_denied` | Matching `a.id` & `a.state_nonce` | Marks `Failed(Denied)`, audits `ConnectEnded(Denied, BrowserAnswered)`, answers `CallbackPage::Failed` |
| `Waiting(a)` | Callback with invalid/forged/expired bundle | Matching `a.id` & `a.state_nonce` | Marks `Failed(Rejected)`, audits `ConnectEnded(Rejected, BrowserAnswered)`, answers `CallbackPage::Failed` |
| `Waiting(a)` | Callback with valid bundle, vault locked or rotated | `access.generation() != Some(a.generation)` | Refuses vault write, marks `Failed(VaultLocked)`, audits `ConnectEnded(VaultLocked, VaultLocked)`, answers `CallbackPage::Failed` |
| `Waiting(a)` | Callback with valid bundle, `Connected` audit fails | `store.save(a.generation)` succeeded, `audit.record(Connected)` failed | Deletes uncommitted vault entry in `a.generation`, marks `Failed(AuditUnavailable)`, answers `CallbackPage::Failed` |
| `Waiting(a)` | Callback with valid bundle | Signature, claims, `a.generation`, vault save, and `Connected` audit succeed | Transitions to `Idle` (status reads `Connected` from vault), answers `CallbackPage::Connected` |
| `Waiting(a)` | Wait deadline elapses | `active.id == a.id && !a.saving` | Drops listener, marks `Failed(Expired)`, audits `ConnectEnded(Expired, DeadlinePassed)` |
| `Connected` | `disconnect(caller)` | Vault unlocked (`g`), `DisconnectRequested` audited | Cancels any waiting attempt, deletes vault entry in `g`, audits `Disconnected` (or `DisconnectFailed` on store error) |
