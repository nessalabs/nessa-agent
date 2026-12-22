import type { RpcRequester } from "../application/session-port.js"
import { NessaVaultError } from "../application/vault-error.js"
import {
  ProductMethod,
  VaultErrorCode,
  VaultPassphraseChangeState,
  type VaultStatus,
  type VaultPassphraseChangeStatus,
  type VaultRecoveryCode,
} from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"
/** Local vault controls. The connection that unlocks owns the lease. Closing it
 * locks the vault; no method returns credentials or keys. Calls are not replayed.
 * Keep passphrases transient and out of logs, settings and persisted UI state. */
export type VaultApi = {
  /** Read lifecycle state without reading a secret entry. */
  status(): Promise<VaultStatus>
  /** Create encrypted storage with a new passphrase. Never overwrites a vault. */
  setup(passphrase: string): Promise<VaultStatus>
  /** Verify the passphrase and retain unlock until this owner connection closes. */
  unlock(passphrase: string): Promise<VaultStatus>
  /** Change the owning session's passphrase, then seal the vault. Success is
   * Locked; explicitly unlock with the new phrase before protected use. A lost
   * answer is not replayed: try the new phrase first, then the old phrase. */
  changePassphrase(passphrase: string): Promise<VaultPassphraseChangeStatus>
  /** Make a recovery code for the person to write down. It opens nothing until
   * `confirmRecoveryCode` is given it back on this connection. */
  makeRecoveryCode(): Promise<VaultRecoveryCode>
  /** Give back the code just made. From then on it opens this vault, and a
   * vault not made yet may take a short password. After a lost answer keep both
   * codes: the vault opens with one of them. */
  confirmRecoveryCode(code: string): Promise<VaultStatus>
  /** Open the vault with the person's recovery code. Set a password next. */
  unlockWithRecoveryCode(code: string): Promise<VaultStatus>
  /** Clear this connection's retained unlock; does not delete stored data. */
  lock(): Promise<VaultStatus>
}
const lostAnswers: Readonly<Partial<Record<string, VaultErrorCode>>> = {
  [ProductMethod.VaultChangePassphrase]: VaultErrorCode.VaultChangeNotConfirmed,
  [ProductMethod.VaultConfirmRecoveryCode]: VaultErrorCode.VaultRecoveryCodeNotConfirmed,
}
export function createVaultApi(port: RpcRequester): VaultApi {
  const session = checkedRequests(port)
  async function call<Answer = VaultStatus>(
    method: string,
    params: Record<string, unknown> = {},
  ) {
    try {
      const answer = await session.request(method, params)
      if (
        method === ProductMethod.VaultChangePassphrase &&
        (answer as VaultStatus).state !== VaultPassphraseChangeState.Locked
      )
        throw new Error("Invalid passphrase change state")
      return answer as Answer
    } catch (cause) {
      throw new NessaVaultError(cause, lostAnswers[method])
    }
  }
  return {
    status: () => call(ProductMethod.VaultStatus),
    setup: (passphrase) => call(ProductMethod.VaultSetup, { passphrase }),
    unlock: (passphrase) => call(ProductMethod.VaultUnlock, { passphrase }),
    changePassphrase: async (passphrase) => {
      await call(ProductMethod.VaultChangePassphrase, { passphrase })
      return { state: VaultPassphraseChangeState.Locked }
    },
    makeRecoveryCode: () => call<VaultRecoveryCode>(ProductMethod.VaultMakeRecoveryCode),
    confirmRecoveryCode: (code) => call(ProductMethod.VaultConfirmRecoveryCode, { code }),
    unlockWithRecoveryCode: (code) =>
      call(ProductMethod.VaultUnlockWithRecoveryCode, { code }),
    lock: () => call(ProductMethod.VaultLock),
  }
}
