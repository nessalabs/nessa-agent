# Feature: Vault passphrase change

## User intent

From [local-vault.md](../../../docs/state/services/gateway/local-vault.md): opening Accounts while the local vault is locked prompts for the passphrase inside Settings layers; changing the passphrase seals the vault so the previous passphrase is rejected and an explicit unlock with the new passphrase is required.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| VAULTPASS-001 | Unlocking a locked vault from Settings › Connections › Accounts, changing the passphrase seals the vault, rejects the old passphrase, and unlocks with the new passphrase. | `spec-test: verification/eval/desktop/stories/vault-passphrase.ts` |

## Scenarios

- `vault-passphrase-change-seals-and-unlocks-with-new-phrase` (`VAULTPASS-001`): open Settings › Connections › Accounts while the vault is locked, verify the unlock dialog renders inside `[data-settings-layers]`, unlock with the initial passphrase, change the passphrase through the Change passphrase dialog, verify the vault seals and rejects the old passphrase, then unlock with the new passphrase.
