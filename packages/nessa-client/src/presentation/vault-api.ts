import type { RpcRequester } from "../application/session-port.js"
import { NessaVaultError } from "../application/vault-error.js"
import {
  ProductMethod,
  VaultPassphraseChangeState,
  type VaultStatus,
  type VaultPassphraseChangeStatus,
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
  /** Clear this connection's retained unlock; does not delete stored data. */
  lock(): Promise<VaultStatus>
}
export function createVaultApi(port: RpcRequester): VaultApi {
  const session = checkedRequests(port)
  async function call(method: string, params: Record<string, unknown> = {}) {
    try {
      const status = (await session.request(method, params)) as VaultStatus
      if (
        method === ProductMethod.VaultChangePassphrase &&
        status.state !== VaultPassphraseChangeState.Locked
      )
        throw new Error("Invalid passphrase change state")
      return status
    } catch (cause) {
      throw new NessaVaultError(cause, method === ProductMethod.VaultChangePassphrase)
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
    lock: () => call(ProductMethod.VaultLock),
  }
}
