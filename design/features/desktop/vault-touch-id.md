# Feature: Vault Touch ID unlock

## User intent

From [local-vault.md](../../../docs/state/services/gateway/local-vault.md): when Touch ID is available, the unlock dialog offers to remember the passphrase ticked by default, subsequent unlocks pass by fingerprint alone, a cancelled biometric prompt leaves the form without an error alert and re-enables Use Touch ID, changed fingerprints drop the saved copy with an alert, and turning off Touch ID in Settings clears the copy and disables the switch.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| TOUCHID-001 | Touch ID unlock offers opt-in ticked, unlocks by fingerprint, handles cancel and changed-fingerprint states without leaking alerts or stale copies, and disables cleanly from Settings. | `spec-test: verification/eval/desktop/stories/vault-touch-id.ts` |
| TOUCHID-002 | The app's own keychain items never bring up a macOS password dialog. An item that a build with another signature saved reads as not kept, and the next save replaces it so that this build can read it. A locked keychain loses nothing. | `test: crates/nessa-keychain/tests/unit/quiet.rs`; the dialogs themselves on a Mac |

## Scenarios

- `touch-id-offer-fingerprint-cancel-changed-and-disable` (`TOUCHID-001`): verify the unlock dialog defaults to saving the passphrase for Touch ID, subsequent locked Accounts opens unlock by fingerprint, a cancelled prompt re-enables Use Touch ID without an alert, changed fingerprints clear the saved copy and display the alert, and toggling the `vault-touch-id` switch off clears the saved passphrase and disables the switch.
- `another-build-replaced-and-locked-kept` (`TOUCHID-002`): a secret saved by another build is refused, then replaced and readable; a locked keychain keeps what it holds.
