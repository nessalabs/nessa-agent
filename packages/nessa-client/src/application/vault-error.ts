import { NessaRpcError } from "../ports/rpc-error.js"
import { VaultErrorCode } from "../generated/product.js"
export class NessaVaultError extends Error {
  readonly refusal: VaultErrorCode | undefined
  constructor(cause: unknown, lost?: VaultErrorCode) {
    const code =
      cause instanceof NessaRpcError
        ? cause.code === "forbidden"
          ? VaultErrorCode.VaultForbidden
          : cause.code
        : undefined
    const refusal = Object.values(VaultErrorCode).find((known) => known === code) ?? lost
    super(refusal ? `Vault operation refused (${refusal})` : "Vault unavailable")
    this.name = "NessaVaultError"
    this.refusal = refusal
  }
}
