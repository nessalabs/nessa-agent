# Nessa Cloud sign-in

## User intent

A person signs in to Nessa Cloud from `Settings › Connections › Accounts › Nessa Cloud` to link their local Nessa gateway for encrypted webhooks and hosted device relay (`#2063`). Choosing **Sign in…** opens a native Nessa dialog presenting **Continue with Google**, **Continue with Apple**, **Continue with GitHub**, and **Continue with email**, and opens the chosen flow in the person's external system browser by default so passkeys and browser sessions work cleanly.

The gateway holds its own Ed25519 identity key, listens on an ephemeral loopback callback (`/nessa-cloud/callback`), verifies the returned Ed25519 `hooksAdmissionToken` offline against the pinned Nessa Cloud issuer public key (`protocol/defaults/nessa-cloud.json`) and this gateway's Ed25519 public key, encrypts the connection in the unlocked vault under that unlock generation, and records durable audit evidence for every connect, cancel, end, and disconnect transition.

## Requirements

- **NCLOUD-001**: The gateway accepts an enrollment callback bundle only when its `state` matches the active attempt, its `hooksAdmissionToken` carries a valid Ed25519 signature under the pinned issuer public key over `nessa-hooks-admission-v1\0 || payload`, its signed `gateway_key` matches this gateway's Ed25519 public key, its signed `exp` is after the current wall clock, and the outer bundle metadata (`userId`, `tier`, `expiresAt`, `hooksUrl`) agrees with the signed claims and configured hooks origin.
  Required scenarios: valid-bundle-verified, forged-or-mismatched-bundle-rejected
- **NCLOUD-002**: Every sign-in attempt, browser cancellation, deadline expiry, vault lock generation change, and disconnect is fenced by the vault unlock generation that admitted it and writes durable secret-free audit records before reporting completion; a vault lock or generation change while the browser is open refuses persistence without overwriting the new generation, and an audit failure removes any uncommitted vault entry.
  Required scenarios: sign-in-saved-and-audited, vault-locked-mid-attempt-refused, audit-failure-rolls-back-save, disconnect-audited
- **NCLOUD-003**: `Settings › Connections › Accounts › Nessa Cloud` opens a native Nessa dialog with Google, Apple, GitHub, and email sign-in choices, launches the gateway's enrollment URL in the external browser (`openInBrowser`) with the chosen provider hint, polls until connected, and renders connected account details and disconnect controls without exposing any token to the window.
  Required scenarios: modal-launches-provider-in-external-browser, waiting-polls-to-connected-and-disconnects
- **NCLOUD-004**: The sign-in address names this computer as one stable `device`, made from the gateway's public key. The bundle's `accountToken` is kept only when nessa-cloud signed it as an account token for this account and this device, and its times are valid; otherwise the whole sign-in is refused. It stays in the vault and out of logs, and is the only token sent to Nessa pages. An answer without one is refused as well: every feature works under the sign-in the token proves, so a sign-in without it would do nothing.
  Required scenarios: account-token-is-kept-for-its-account-and-device-only, sign-in-without-an-account-token-still-connects, sign-in-names-this-device, account-token-survives-the-vault
- **NCLOUD-005**: Nothing about the person and no token can be read from an address the browser opens. The gateway makes a new X25519 pair for every attempt and sends only the public half, `sealing`. It opens the answer with the private half, this `device` and this attempt's `state`, as IDENT-006 of the nessa-cloud contract says. An answer that is readable, or locked for another attempt, ends the sign-in as rejected. The private half stays in memory and goes when the attempt ends.
  Required scenarios: only-the-attempt-that-asked-opens-the-answer

## Plan

- [x] `protocol` Add `protocol/defaults/nessa-cloud.json` and `nessaCloud.{status,signIn,cancelSignIn,disconnect}` under `credential.manage`, then regenerate protocol bindings and `@nessa/client` `NessaCloudApi`.
- [x] `gateway` Build `crates/nessa-gateway/src/nessa_cloud` (`domain`, `application`, `infrastructure`) with offline Ed25519 admission verification, generation-fenced vault storage, loopback callback listener, and durable private audit files, composed in `nessa-server`.
- [x] `desktop` Build `NessaCloudRow` and `NessaCloudSignInDialog` in `src/desktop/settings` wired through `openInBrowser(hasNativeHost())`.

## Verification

- Rust tests `spec_ncloud_001_valid_bundle_verified`, `spec_ncloud_001_forged_or_mismatched_bundle_rejected`, `spec_ncloud_002_sign_in_saved_and_audited`, `spec_ncloud_002_vault_locked_mid_attempt_refused`, `spec_ncloud_002_audit_failure_rolls_back_save`, and `spec_ncloud_002_disconnect_audited` in `crates/nessa-gateway/src/nessa_cloud/`.
- Rust tests `spec_ncloud_004_*` in `crates/nessa-gateway/tests/nessa_cloud/enrollment.rs`. `account-token-survives-the-vault` is `spec_ncloud_002_disconnect_audited` in the same file.
- Rust test `spec_ncloud_005_only_the_attempt_that_asked_opens_the_answer` in the same file, and the contract's own vectors in `crates/nessa-cloud-sealing/tests/vectors.rs`. The window story `NCLOUD-003` also reads the address the browser kept.
- Vitest tests `[NCLOUD-003|test|modal-launches-provider-in-external-browser]` and `[NCLOUD-003|test|waiting-polls-to-connected-and-disconnects]` in `src/desktop/settings/ui/nessa-cloud-row.test.tsx`.
