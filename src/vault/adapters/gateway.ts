import { NessaVaultError, type VaultApi } from "@nessa/client/internal"
import {
  VaultRefusal,
  type VaultFailure,
  type VaultSource,
  type VaultState,
} from "../application/ports"
/** Browser development uses its existing authenticated product connection. */
export function gatewayVault(
  connected: () => Promise<{ readonly vault: VaultApi }>,
): VaultSource {
  async function call<Answer>(
    ask: (vault: VaultApi) => Promise<Answer>,
    lost: VaultFailure = "vault_unavailable",
  ): Promise<Answer> {
    try {
      const { vault } = await connected()
      return await ask(vault)
    } catch (cause) {
      throw new VaultRefusal(
        cause instanceof NessaVaultError && cause.refusal ? cause.refusal : lost,
      )
    }
  }
  const state = async (
    ask: (vault: VaultApi) => Promise<{ readonly state: VaultState }>,
    lost?: VaultFailure,
  ) => (await call(ask, lost)).state
  return {
    status: () => call((vault) => vault.status()),
    setup: (p) => state((vault) => vault.setup(p)),
    unlock: (p) => state((vault) => vault.unlock(p)),
    changePassphrase: (p) =>
      state((vault) => vault.changePassphrase(p), "vault_change_not_confirmed"),
    makeRecoveryCode: async () => (await call((vault) => vault.makeRecoveryCode())).code,
    confirmRecoveryCode: (code) =>
      state(
        (vault) => vault.confirmRecoveryCode(code),
        "vault_recovery_code_not_confirmed",
      ),
    unlockWithRecoveryCode: (code) =>
      state((vault) => vault.unlockWithRecoveryCode(code)),
    lock: () => state((vault) => vault.lock()),
  }
}
