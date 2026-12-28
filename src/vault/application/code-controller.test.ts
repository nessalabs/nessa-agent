import { expect, it, vi } from "vitest"
import { RecoveryCodeController } from "./code-controller"
import { VaultRefusal, type VaultState } from "./ports"

const settle = async () => {
  for (let i = 0; i < 6; i += 1) await Promise.resolve()
}
function source() {
  let made = 0
  return {
    makeRecoveryCode: vi.fn(async () => `code ${(made += 1)}`),
    confirmRecoveryCode: vi.fn(async (): Promise<VaultState> => "unlocked"),
  }
}

it("shows the code, takes it typed back and then holds nothing", async () => {
  const backend = source()
  const controller = new RecoveryCodeController(backend)
  controller.start()
  await settle()
  expect(controller.snapshot()).toEqual({ kind: "shown", code: "code 1" })
  controller.saved()
  await controller.confirm("code 1")
  expect(backend.confirmRecoveryCode).toHaveBeenCalledWith("code 1")
  expect(controller.snapshot()).toEqual({ kind: "confirmed" })
})

it("[VAULTSCREEN-002|test|lost-confirmation] a lost confirmation is not sent again", async () => {
  const backend = source()
  backend.confirmRecoveryCode.mockRejectedValueOnce(new Error("socket closed"))
  const controller = new RecoveryCodeController(backend)
  controller.start()
  await settle()
  controller.saved()
  await controller.confirm("code 1")
  expect(controller.snapshot()).toEqual({
    kind: "unsure",
    failure: "vault_recovery_code_not_confirmed",
  })
  await controller.confirm("code 1")
  expect(backend.confirmRecoveryCode).toHaveBeenCalledTimes(1)
})

it("[VAULTSCREEN-003|test|closed-half-way] forgets the code when it closes, and a late answer brings nothing back", async () => {
  const backend = source()
  let answer!: (code: string) => void
  backend.makeRecoveryCode.mockReturnValueOnce(
    new Promise<string>((done) => {
      answer = done
    }),
  )
  const controller = new RecoveryCodeController(backend)
  controller.start()
  controller.stop()
  controller.start()
  answer("late code")
  await settle()
  expect(controller.snapshot()).toEqual({ kind: "shown", code: "code 1" })
  controller.stop()
  expect(controller.snapshot()).toBeUndefined()
})

it("goes back to typing after a typo", async () => {
  const backend = source()
  backend.confirmRecoveryCode.mockRejectedValueOnce(
    new VaultRefusal("vault_recovery_code_invalid"),
  )
  const controller = new RecoveryCodeController(backend)
  controller.start()
  await settle()
  controller.saved()
  await controller.confirm("code l")
  expect(controller.snapshot()).toEqual({
    kind: "typing",
    code: "code 1",
    failure: "vault_recovery_code_invalid",
  })
  await controller.confirm("code 1")
  expect(controller.snapshot()).toEqual({ kind: "confirmed" })
})
