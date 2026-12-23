import {
  refusalAmong,
  refusalCode,
  VaultErrorCode,
  type ClientGroups,
} from "@nessa/client/internal"
import {
  VaultRefusal,
  type VaultFailure,
  type VaultSource,
  type VaultState,
} from "../application/ports"

type Account = ClientGroups["account"]

const declared = refusalAmong(VaultErrorCode)

const vaultRefusal = (cause: unknown): VaultErrorCode | undefined =>
  refusalCode(cause) === "forbidden" ? VaultErrorCode.VaultForbidden : declared(cause)

export function gatewayVault(
  connected: () => Promise<Pick<ClientGroups, "account">>,
): VaultSource {
  async function call<Answer>(
    ask: (account: Account) => Promise<Answer>,
    lost: VaultFailure = "vault_unavailable",
  ): Promise<Answer> {
    try {
      const { account } = await connected()
      return await ask(account)
    } catch (cause) {
      throw new VaultRefusal(vaultRefusal(cause) ?? lost)
    }
  }
  const state = async (
    ask: (account: Account) => Promise<{ readonly state: VaultState }>,
    lost?: VaultFailure,
  ) => (await call(ask, lost)).state
  return {
    status: () => call((account) => account.getVaultStatus()),
    setup: (passphrase) => state((account) => account.createVault({ passphrase })),
    unlock: (passphrase) => state((account) => account.unlockVault({ passphrase })),
    changePassphrase: (passphrase) =>
      state(
        (account) => account.setVaultPassphrase({ passphrase }),
        "vault_change_not_confirmed",
      ),
    makeRecoveryCode: async () =>
      (await call((account) => account.createVaultRecoveryCode())).code,
    confirmRecoveryCode: (code) =>
      state(
        (account) => account.confirmVaultRecoveryCode({ code }),
        "vault_recovery_code_not_confirmed",
      ),
    unlockWithRecoveryCode: (code) =>
      state((account) => account.unlockVaultWithRecoveryCode({ code })),
    lock: () => state((account) => account.lockVault()),
  }
}
