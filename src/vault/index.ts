export {
  VaultProvider,
  useVaultSettled,
  useVaultSource,
  useVaultTouchId,
  useVaultUnlock,
} from "./ui/provider"
export { nativeVault } from "./adapters/native"
export { gatewayVault } from "./adapters/gateway"
export type { VaultSource } from "./application/ports"
