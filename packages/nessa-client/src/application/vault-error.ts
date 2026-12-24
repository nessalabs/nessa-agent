import { NessaRpcError } from "../ports/rpc-error.js"
import { VaultErrorCode } from "../generated/product.js"

export type VaultRefusalCode = VaultErrorCode | "vault_forbidden"

export class NessaVaultError extends Error {
  readonly refusal: VaultRefusalCode | undefined
  constructor(cause: unknown, lost?: VaultErrorCode) {
    const code = cause instanceof NessaRpcError ? cause.code : undefined
    const refusal =
      code === "forbidden"
        ? "vault_forbidden"
        : (Object.values(VaultErrorCode).find((known) => known === code) ?? lost)
    super(refusal ? `Vault operation refused (${refusal})` : "Vault unavailable")
    this.name = "NessaVaultError"
    this.refusal = refusal
  }
}
