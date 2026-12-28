import type { VaultState, VaultStatus } from "@nessa/client/internal"
export interface VaultSource {
  status(): Promise<VaultStatus>
  setup(passphrase: string, remember?: boolean): Promise<VaultState>
  unlock(passphrase: string, remember?: boolean): Promise<VaultState>
  changePassphrase(passphrase: string): Promise<VaultState>
  makeRecoveryCode(): Promise<string>
  confirmRecoveryCode(code: string): Promise<VaultState>
  unlockWithRecoveryCode(code: string): Promise<VaultState>
  lock(): Promise<VaultState>
  readonly biometrics?: VaultBiometrics
}
export interface BiometricStatus {
  readonly available: boolean
  readonly saved: boolean
}
export interface VaultBiometrics {
  status(): Promise<BiometricStatus>
  unlock(): Promise<VaultState>
  forget(): Promise<BiometricStatus>
}
export type { VaultState, VaultStatus } from "@nessa/client/internal"
export const biometricFailures = [
  "biometric_unavailable",
  "biometric_cancelled",
  "biometric_changed",
  "biometric_missing",
] as const
export type BiometricFailure = (typeof biometricFailures)[number]
export type VaultFailure =
  import("@nessa/client/internal").VaultErrorCode | "vault_forbidden" | BiometricFailure
export class VaultRefusal extends Error {
  constructor(readonly code: VaultFailure) {
    super(code)
    this.name = "VaultRefusal"
  }
}
