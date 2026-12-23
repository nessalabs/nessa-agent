import { answeringClient, losing, refusing, type Answers } from "@nessa/client/testing"
import { expect, it, vi } from "vitest"
import { gatewayVault } from "./gateway"

const unlocked = {
  state: "unlocked" as const,
  shortPassword: true,
  retryAfterSeconds: 0,
  recoveryCodeSetAt: 1_798_000_000_000,
}

function over(answers: Answers) {
  const { calls, asked } = answeringClient(answers)
  return { source: gatewayVault(async () => calls), asked }
}

it("preserves committed-with-audit-failure without replay or status refresh", async () => {
  const { source, asked } = over({
    "vault.changePassphrase": () => {
      throw refusing("vault_changed_audit_unavailable", { applied: "unknown" })
    },
  })
  await expect(
    source.changePassphrase("synthetic replacement phrase"),
  ).rejects.toMatchObject({ code: "vault_changed_audit_unavailable" })
  expect(asked).toHaveLength(1)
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

it("says who may not change the vault when the gateway forbids it", async () => {
  const forbidden = () => {
    throw refusing("forbidden")
  }
  const { source } = over({
    "vault.setup": forbidden,
    "vault.changePassphrase": forbidden,
  })
  for (const refused of [source.setup("a phrase"), source.changePassphrase("a phrase")])
    await expect(refused).rejects.toMatchObject({ code: "vault_forbidden" })
})

it("sends a passphrase once, also when its answer is lost", async () => {
  const { source, asked } = over({
    "vault.setup": () => unlocked,
    "vault.unlock": () => {
      throw losing()
    },
    "vault.changePassphrase": () => {
      throw losing()
    },
    "vault.lock": () => ({ ...unlocked, state: "locked" }),
  })
  const passphrase = "synthetic phrase"
  expect(await source.setup(passphrase)).toBe("unlocked")
  await expect(source.unlock(passphrase)).rejects.toMatchObject({
    code: "vault_unavailable",
  })
  await expect(source.changePassphrase(passphrase)).rejects.toMatchObject({
    code: "vault_change_not_confirmed",
  })
  expect(await source.lock()).toBe("locked")
  expect(asked).toEqual([
    { method: "vault.setup", params: { passphrase } },
    { method: "vault.unlock", params: { passphrase } },
    { method: "vault.changePassphrase", params: { passphrase } },
    { method: "vault.lock", params: {} },
  ])
})

it("[VAULTSCREEN-008|test|gateway-operations] offers the same code steps through the gateway", async () => {
  let answered = true
  const { source, asked } = over({
    "vault.status": () => unlocked,
    "vault.makeRecoveryCode": () => ({ code: "AAAA-BBBB" }),
    "vault.confirmRecoveryCode": () => {
      if (answered) return unlocked
      throw losing()
    },
    "vault.unlockWithRecoveryCode": () => {
      throw refusing("vault_wrong_recovery_code")
    },
  })
  expect(await source.status()).toEqual(unlocked)
  expect(await source.makeRecoveryCode()).toBe("AAAA-BBBB")
  await source.confirmRecoveryCode("AAAA-BBBB")
  await expect(source.unlockWithRecoveryCode("AAAA")).rejects.toMatchObject({
    code: "vault_wrong_recovery_code",
  })
  answered = false
  await expect(source.confirmRecoveryCode("AAAA-BBBB")).rejects.toMatchObject({
    code: "vault_recovery_code_not_confirmed",
  })
  expect(
    asked.filter(({ method }) => method === "vault.confirmRecoveryCode"),
  ).toHaveLength(2)
})
