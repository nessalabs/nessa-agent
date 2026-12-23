import { expect, it, vi } from "vitest"
import { NessaVaultError, NessaRpcError, type VaultApi } from "@nessa/client/internal"
import { gatewayVault } from "./gateway"
it("preserves committed-with-audit-failure without replay or status refresh", async () => {
  const request = vi.fn(async () => {
    throw new NessaVaultError(
      new NessaRpcError("vault_changed_audit_unavailable", "synthetic secret"),
    )
  })
  const at = async (state: "locked" | "unlocked") => ({
    state,
    shortPassword: true,
    retryAfterSeconds: 0,
  })
  const vault: VaultApi = {
    changePassphrase: request,
    status: () => at("locked"),
    setup: () => at("unlocked"),
    unlock: () => at("unlocked"),
    unlockWithRecoveryCode: () => at("unlocked"),
    confirmRecoveryCode: () => at("unlocked"),
    makeRecoveryCode: async () => ({ code: "" }),
    lock: () => at("locked"),
  }
  const source = gatewayVault(async () => ({ vault }))
  await expect(
    source.changePassphrase("synthetic replacement phrase"),
  ).rejects.toMatchObject({ code: "vault_changed_audit_unavailable" })
  expect(request).toHaveBeenCalledTimes(1)
})
it("discards arbitrary failures as unconfirmed for a change", async () => {
  const connected = vi.fn(async () => {
    throw new Error("synthetic private transport text")
  })
  await expect(
    gatewayVault(connected).changePassphrase("synthetic replacement phrase"),
  ).rejects.toMatchObject({ code: "vault_change_not_confirmed" })
  expect(connected).toHaveBeenCalledTimes(1)
})
it("[VAULTSCREEN-008|test|gateway-operations] offers the same code steps through the gateway", async () => {
  const at = async () => ({
    state: "unlocked" as const,
    shortPassword: true,
    retryAfterSeconds: 0,
    recoveryCodeSetAt: 1_798_000_000_000,
  })
  const confirmRecoveryCode = vi.fn(at)
  const vault: VaultApi = {
    status: at,
    setup: at,
    unlock: at,
    lock: at,
    changePassphrase: async () => ({ state: "locked" }),
    makeRecoveryCode: async () => ({ code: "AAAA-BBBB" }),
    confirmRecoveryCode,
    unlockWithRecoveryCode: async () => {
      throw new NessaVaultError(
        new NessaRpcError("vault_wrong_recovery_code", "synthetic secret"),
      )
    },
  }
  const source = gatewayVault(async () => ({ vault }))
  expect(await source.status()).toEqual(await at())
  expect(await source.makeRecoveryCode()).toBe("AAAA-BBBB")
  await source.confirmRecoveryCode("AAAA-BBBB")
  await expect(source.unlockWithRecoveryCode("AAAA")).rejects.toMatchObject({
    code: "vault_wrong_recovery_code",
  })
  confirmRecoveryCode.mockRejectedValueOnce(new Error("synthetic lost response"))
  await expect(source.confirmRecoveryCode("AAAA-BBBB")).rejects.toMatchObject({
    code: "vault_recovery_code_not_confirmed",
  })
  expect(confirmRecoveryCode).toHaveBeenCalledTimes(2)
})
