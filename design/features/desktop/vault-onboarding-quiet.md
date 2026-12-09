# Feature: Quiet vault onboarding

## User intent

From [local-vault.md](../../../docs/state/services/gateway/local-vault.md): the onboarding setup window asks for nothing it does not need and opens with no vault unlock dialog even when the local vault is locked.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| VAULTQUIET-001 | Opening the desktop setup surface while the local vault is locked renders the setup window without opening a `[data-vault-dialog]` on its own. | `spec-test: verification/eval/desktop/stories/vault-onboarding-quiet.ts` |

## Scenarios

- `onboarding-setup-window-does-not-open-vault-dialog-on-mount` (`VAULTQUIET-001`): mount `/index.html?surface=setup` with a locked vault host bridge, wait for `.nessa-setup-window` and its heading to render, and assert zero `[data-vault-dialog]` elements and zero console/page errors.
