/** Shared vault setup/unlock dialog and typed source, reusable by protected features.
 * Application state retains lifecycle only; adapters own native/gateway transport. */
export {
  VaultProvider,
  useVaultSettled,
  useVaultTouchId,
  useVaultUnlock,
} from "./ui/provider"
export { VaultPassphraseControl } from "./ui/change-control"
export { VaultRecoveryCodeControl, VaultRecoveryCodeDialog } from "./ui/code-control"
export { CodeField as VaultCodeField } from "./ui/recovery-code"
export { nativeVault } from "./adapters/native"
export { gatewayVault } from "./adapters/gateway"
export type { VaultSource } from "./application/ports"
