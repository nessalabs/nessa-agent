import type { VaultSource, VaultState, VaultStatus } from "../application/ports"

export const standingAt = (
  state: VaultState,
  more: Partial<VaultStatus> = {},
): VaultStatus => ({ state, shortPassword: true, retryAfterSeconds: 0, ...more })

export const vaultAt = (
  state: VaultState,
  more: Partial<VaultSource> = {},
): VaultSource => ({
  status: async () => standingAt(state),
  setup: async () => "unlocked",
  unlock: async () => "unlocked",
  lock: async () => "locked",
  changePassphrase: async () => "locked",
  makeRecoveryCode: async () => "AAAA-BBBB-CCCC-DDDD-EEEE-FFFF-GGGG",
  confirmRecoveryCode: async () => "unlocked",
  unlockWithRecoveryCode: async () => "unlocked",
  ...more,
})
