# Nessa Cloud account enrollment

Issue: `#2063`. Feature rules: `design/features/desktop/nessa-cloud-sign-in.md`.

## Ownership

1. **Defaults (`protocol/defaults/nessa-cloud.json`):** Single owner of the released `webUrl` (`https://cloud.nessalabs.ai`), `hooksUrl` (`https://eu1.hooks.nessalabs.ai`), and pinned Ed25519 `issuerPublicKey`. Composition may point `NESSA_CLOUD_APP` at a test configuration file; `http://` is admitted only on loopback hosts.
2. **Gateway identity (`<namespace>/nessa-cloud/gateway-key`):** Solely owned by `nessa_cloud::infrastructure::CloudGatewayIdentity`: a dedicated 32-byte Ed25519 seed created private (`0600`) on demand, independent of whether Native device pairing is enabled.
3. **Admission verification (`nessa_cloud::infrastructure::Ed25519CloudTokenVerifier` + `nessa_cloud::domain`):** Verifies the Ed25519 signature over `b"nessa-hooks-admission-v1\0" || payload_bytes` under `issuerPublicKey`, checks `claims.gateway_key == this_gateway_public_key`, checks `claims.exp > now_seconds`, requires exact agreement between signed claims (`user_id`, `tier`, `exp`) and outer callback metadata (`userId`, `tier`, `expiresAt`, `hooksUrl`), validates any `relayUrl` syntax through `nessa_protocol::relay::RelayAddress` without persisting an unsigned relay owner, and enforces strict non-trimmed bounds shared with `protocol/product/v1.json`.
4. **Encrypted storage (`nessa_vault`, entry `nessa-cloud.account`):** Solely read, written, and deleted by `VaultCloudConnectionStore` via generation-fenced `Vault::unlocked_generation`, `read_in`, `write_in`, and `delete_in`, preserving `Failure::Locked` as `StoreError::Locked`. Tokens never cross the product WebSocket.
5. **Audit (`<namespace>/conversations/audit/nessa-cloud`):** Durable private JSON files per operation event (`connect-requested`, `connected`, `connect-ended`, `connect-cancelled`, `disconnect-requested`, `disconnected`, `disconnect-failed`).
6. **Desktop UI (`src/desktop/settings`):** `nessaCloudGateway` maps `@nessa/client` types, refusal codes, and sign-in causes via total tables; `NessaCloudRow` and `NessaCloudSignInDialog` present Google, Apple, GitHub, and email sign-in choices in a native Nessa dialog and open the gateway's enrollment URL in the external browser via `openInBrowser`, checking both mount and gateway-owner identity across awaits.

## Sign-in state and ordering table (Gate 15)

| State | Event | Guard / Check | Transition & Side Effects |
| --- | --- | --- | --- |
| `Idle` / `Failed(_)` | `start_sign_in(caller, provider)` | Vault unlocked (`generation = Some(g)`), `ConnectRequested` audited, loopback callback opened, `access.generation() == Some(g)` re-checked after every await | `Waiting { id, generation: g, state_nonce, url, provider }`; spawns bounded wait task |
| `Waiting(a)` (`a.generation == g`) | `start_sign_in(caller2, provider2)` | Vault unlocked (`g`); `ConnectCancelled` audited **before** new `ConnectRequested`; `access.generation() == Some(g)` re-checked after every await | Aborts `a.task`, audits `ConnectCancelled { by: caller2 }` on `a.operation_id`, then opens and audits `Waiting(b)` (no orphaned `ConnectRequested` if `ConnectCancelled` fails) |
| `Waiting(a)` (`Some(a.generation) != current_generation`) | `status` / `current_connection` / `start_sign_in` / `cancel_sign_in` / `disconnect` | Vault locked (`None`) or rotated to a new unlock generation | Aborts `a.task` and audits `ConnectEnded(VaultLocked, VaultLocked)` on `a.operation_id` before answering (`Locked` for `status`, `VaultLocked` for mutations) |
| `Waiting(a)` (`a.generation == g`) | `cancel_sign_in(caller2)` | Vault unlocked (`g`) across mutex wait | Aborts `a.task`, transitions to `Idle`, audits `ConnectCancelled { by: caller2 }` on `a.operation_id` |
| `Waiting(a)` | Callback with duplicate `state` (any param order) or `query.state != a.state_nonce` | Ambiguous or mismatched state | Answers browser `CallbackPage::Failed`; stays `Waiting(a)` |
| `Waiting(a)` | Callback with `error=access_denied` | Matching `a.id` & `a.state_nonce` under `changes` mutex | Marks `Failed(Denied)`, audits `ConnectEnded(Denied, BrowserAnswered)`, answers `CallbackPage::Failed` |
| `Waiting(a)` | Callback with invalid/forged/expired bundle or duplicate payload keys | Matching `a.id` & `a.state_nonce` under `changes` mutex | Marks `Failed(Rejected)`, audits `ConnectEnded(Rejected, BrowserAnswered)`, answers `CallbackPage::Failed` |
| `Waiting(a)` | Callback with valid bundle, vault locked or rotated | `access.generation() != Some(a.generation)` or `StoreError::Locked` | Refuses vault write, marks `Failed(VaultLocked)`, audits `ConnectEnded(VaultLocked, VaultLocked)`, answers `CallbackPage::Failed` |
| `Waiting(a)` | Callback with valid bundle, `Connected` audit fails | `prior = store.load(g)` read before `store.save(g)`; `audit.record(Connected)` fails | Restores `Some(prior)` in `g` (or deletes entry when `prior` was `None`), marks `Failed(AuditUnavailable)`, answers `CallbackPage::Failed` |
| `Waiting(a)` | Callback with valid bundle | Signature, claims, `a.generation`, vault save, and `Connected` audit succeed | Transitions to `Idle` (status reads `Connected` from vault), answers `CallbackPage::Connected` |
| `Waiting(a)` | Wait deadline elapses | `claim_running_attempt(a.id)` under `changes` mutex | Drops listener, marks `Failed(Expired)`, audits `ConnectEnded(Expired, DeadlinePassed)` |
| `Connected` | `disconnect(caller)` | Vault unlocked (`g`) across mutex wait, `DisconnectRequested` audited | Cancels any waiting attempt, deletes vault entry in `g`, audits `Disconnected` (or `DisconnectFailed` + `VaultLocked`/`StorageUnavailable` on store error) |
