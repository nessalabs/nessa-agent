import { describe, it, expect, vi } from "vitest"
import { VaultController } from "./controller"
import {
  VaultRefusal,
  type VaultSource,
  type VaultState,
  type VaultStatus,
} from "./ports"
import { standingAt } from "../testing/standing"
function deferred<T>() {
  let resolve!: (value: T) => void
  const promise = new Promise<T>((done) => {
    resolve = done
  })
  return { promise, resolve }
}
function source(state: VaultState): VaultSource {
  return {
    status: vi.fn(async () => standingAt(state)),
    makeRecoveryCode: vi.fn(async () => "synthetic code"),
    confirmRecoveryCode: vi.fn(async (): Promise<VaultState> => "unconfigured"),
    unlockWithRecoveryCode: vi.fn(async (): Promise<VaultState> => "unlocked"),
    setup: vi.fn(async (): Promise<VaultState> => "unlocked"),
    unlock: vi.fn(async (): Promise<VaultState> => "unlocked"),
    lock: vi.fn(async (): Promise<VaultState> => "locked"),
    changePassphrase: vi.fn(async (): Promise<VaultState> => "locked"),
  }
}
async function settle() {
  for (let i = 0; i < 12; i += 1) await Promise.resolve()
}
describe("one reusable vault dialog", () => {
  it("coalesces concurrent requests and keeps passphrases out of its snapshot", async () => {
    const backend = source("unconfigured")
    const controller = new VaultController(backend)
    const first = controller.ensure()
    const second = controller.ensure()
    expect(second).toBe(first)
    await Promise.resolve()
    expect(controller.snapshot().kind).toBe("setup")
    const saving = deferred<VaultState>()
    vi.mocked(backend.setup).mockReturnValue(saving.promise)
    const submit = controller.submit("private test passphrase")
    expect(controller.snapshot()).toEqual({
      kind: "setup",
      standing: standingAt("unconfigured"),
      busy: true,
      failure: undefined,
    })
    expect(JSON.stringify(controller.snapshot())).not.toContain("private test")
    saving.resolve("unlocked")
    await submit
    expect(await first).toBe(true)
    expect(await second).toBe(true)
    expect(controller.snapshot().kind).toBe("closed")
  })
  it("does not flash a modal for an already-unlocked source", async () => {
    const controller = new VaultController(source("unlocked"))
    const pending = controller.ensure()
    expect(controller.snapshot().kind).toBe("closed")
    expect(await pending).toBe(true)
  })
  it("cancels without invoking secret access and can be opened again", async () => {
    const backend = source("locked")
    const controller = new VaultController(backend)
    const first = controller.ensure()
    await Promise.resolve()
    controller.cancel()
    expect(await first).toBe(false)
    expect(backend.unlock).not.toHaveBeenCalled()
    const next = controller.ensure()
    await Promise.resolve()
    await controller.submit("test passphrase words")
    expect(await next).toBe(true)
  })
  it("drops a late status response after StrictMode cleanup and remount", async () => {
    const backend = source("locked")
    const old = deferred<VaultStatus>()
    vi.mocked(backend.status).mockReturnValueOnce(old.promise)
    const controller = new VaultController(backend)
    const pending = controller.ensure()
    controller.dispose()
    expect(await pending).toBe(false)
    controller.activate()
    const next = controller.ensure()
    await Promise.resolve()
    expect(controller.snapshot().kind).toBe("unlock")
    old.resolve(standingAt("unlocked"))
    await Promise.resolve()
    expect(controller.snapshot().kind).toBe("unlock")
    controller.cancel()
    expect(await next).toBe(false)
  })
  it("shows a typed refusal and switches to unlock after committed setup", async () => {
    const backend = source("unconfigured")
    const controller = new VaultController(backend)
    const pending = controller.ensure()
    await Promise.resolve()
    vi.mocked(backend.setup).mockRejectedValue(
      new VaultRefusal("vault_migration_unavailable"),
    )
    vi.mocked(backend.status).mockResolvedValue(standingAt("locked"))
    await controller.submit("test passphrase words")
    expect(controller.snapshot()).toEqual({
      kind: "unlock",
      way: "password",
      standing: standingAt("locked"),
      busy: false,
      failure: "vault_migration_unavailable",
    })
    controller.cancel()
    expect(await pending).toBe(false)
  })
  it("[VAULTSCREEN-010|test|refusal-stays-after-a-return] still says why the password was refused after the window is returned to", async () => {
    const backend = source("locked")
    const controller = new VaultController(backend)
    void controller.ensure()
    await settle()
    vi.mocked(backend.unlock).mockRejectedValueOnce(
      new VaultRefusal("vault_wrong_passphrase"),
    )
    await controller.submit("not the passphrase")
    controller.refreshPending()
    await settle()
    expect(controller.snapshot()).toMatchObject({
      kind: "unlock",
      busy: false,
      failure: "vault_wrong_passphrase",
    })
    controller.cancel()
    void controller.ensure()
    await settle()
    expect(controller.snapshot()).not.toHaveProperty("failure")
  })
  it("[VAULTSCREEN-010|test|passing-refusal-goes] drops a refusal that was about the moment once the vault is read again", async () => {
    const backend = source("locked")
    const controller = new VaultController(backend)
    void controller.ensure()
    await settle()
    vi.mocked(backend.unlock).mockRejectedValueOnce(
      new VaultRefusal("vault_session_owned"),
    )
    await controller.submit("private test passphrase")
    expect(controller.snapshot()).toMatchObject({ failure: "vault_session_owned" })
    controller.refreshPending()
    await settle()
    expect(controller.snapshot()).toMatchObject({ kind: "unlock", busy: false })
    expect(controller.snapshot()).not.toHaveProperty("failure")
  })
  it("[VAULTSCREEN-010|test|form-stays-after-a-return] keeps the form when the vault cannot be read on a return", async () => {
    const backend = source("locked")
    const controller = new VaultController(backend)
    const pending = controller.ensure()
    await settle()
    const form = controller.snapshot()
    vi.mocked(backend.status).mockRejectedValueOnce(new Error("offline"))
    controller.refreshPending()
    await settle()
    expect(controller.snapshot()).toBe(form)
    await controller.submit("private test passphrase")
    expect(await pending).toBe(true)
  })
  it("ignores a focus read that finishes during unlock", async () => {
    const backend = source("locked")
    const controller = new VaultController(backend)
    const accepted = controller.ensure()
    await Promise.resolve()
    const read = deferred<VaultStatus>()
    vi.mocked(backend.status).mockReturnValueOnce(read.promise)
    controller.refreshPending()
    const unlock = deferred<VaultState>()
    vi.mocked(backend.unlock).mockReturnValueOnce(unlock.promise)
    const submitting = controller.submit("private test passphrase")
    read.resolve(standingAt("locked"))
    await Promise.resolve()
    expect(controller.snapshot()).toEqual({
      kind: "unlock",
      way: "password",
      standing: standingAt("locked"),
      busy: true,
      failure: undefined,
    })
    unlock.resolve("unlocked")
    await submitting
    expect(await accepted).toBe(true)
  })
  it("does not reopen an old failed submit after remount completes", async () => {
    const backend = source("locked")
    const controller = new VaultController(backend)
    const old = controller.ensure()
    await Promise.resolve()
    const read = deferred<VaultStatus>()
    vi.mocked(backend.unlock).mockRejectedValueOnce(
      new VaultRefusal("vault_wrong_passphrase"),
    )
    vi.mocked(backend.status).mockReturnValueOnce(read.promise)
    const submitting = controller.submit("private test passphrase")
    await vi.waitFor(() => expect(backend.status).toHaveBeenCalledTimes(2))
    controller.dispose()
    controller.activate()
    vi.mocked(backend.status).mockResolvedValueOnce(standingAt("unlocked"))
    expect(await controller.ensure()).toBe(true)
    read.resolve(standingAt("locked"))
    await submitting
    expect(await old).toBe(false)
    expect(controller.snapshot()).toEqual({ kind: "closed" })
  })
})
describe("Touch ID in the unlock dialog", () => {
  function withTouchId(saved: boolean) {
    const backend = source("locked")
    let kept = saved
    const unlock = vi.fn(async (): Promise<VaultState> => "unlocked")
    const biometrics = {
      status: vi.fn(async () => ({ available: true, saved: kept })),
      unlock,
      forget: vi.fn(async () => {
        kept = false
        return { available: true, saved: false }
      }),
    }
    return {
      backend: { ...backend, biometrics } satisfies VaultSource,
      biometrics,
      forgetCopy: () => {
        kept = false
      },
    }
  }
  it("offers to keep a typed passphrase and passes the choice on", async () => {
    const { backend, biometrics } = withTouchId(false)
    const controller = new VaultController(backend)
    const pending = controller.ensure()
    await settle()
    expect(controller.snapshot()).toEqual({
      kind: "unlock",
      way: "password",
      standing: standingAt("locked"),
      busy: false,
      biometric: { available: true, saved: false },
    })
    expect(biometrics.unlock).not.toHaveBeenCalled()
    await controller.submit("private test passphrase", true)
    expect(backend.unlock).toHaveBeenCalledWith("private test passphrase", true)
    expect(await pending).toBe(true)
  })
  it("never asks to remember where Touch ID is not available", async () => {
    const backend = source("locked")
    const controller = new VaultController(backend)
    void controller.ensure()
    await settle()
    await controller.submit("private test passphrase", true)
    expect(backend.unlock).toHaveBeenCalledWith("private test passphrase", false)
  })
  it("asks for the fingerprint on its own once, and a pass unlocks", async () => {
    const { backend, biometrics } = withTouchId(true)
    const controller = new VaultController(backend)
    const pending = controller.ensure()
    await settle()
    expect(await pending).toBe(true)
    expect(biometrics.unlock).toHaveBeenCalledTimes(1)
    expect(backend.unlock).not.toHaveBeenCalled()
  })
  it("leaves the form after a dismissed prompt, without a failure or a second prompt", async () => {
    const { backend, biometrics } = withTouchId(true)
    biometrics.unlock.mockRejectedValueOnce(new VaultRefusal("biometric_cancelled"))
    const controller = new VaultController(backend)
    const pending = controller.ensure()
    await settle()
    expect(controller.snapshot()).toEqual({
      kind: "unlock",
      way: "password",
      standing: standingAt("locked"),
      busy: false,
      biometric: { available: true, saved: true },
    })
    // The window regains focus when the system prompt closes.
    controller.refreshPending()
    await settle()
    expect(biometrics.unlock).toHaveBeenCalledTimes(1)
    await controller.useBiometric()
    expect(biometrics.unlock).toHaveBeenCalledTimes(2)
    expect(await pending).toBe(true)
  })
  it("says the fingerprints changed and offers to keep the passphrase again", async () => {
    const { backend, biometrics, forgetCopy } = withTouchId(true)
    biometrics.unlock.mockImplementationOnce(async () => {
      forgetCopy()
      throw new VaultRefusal("biometric_changed")
    })
    const controller = new VaultController(backend)
    void controller.ensure()
    await settle()
    expect(controller.snapshot()).toEqual({
      kind: "unlock",
      way: "password",
      standing: standingAt("locked"),
      busy: false,
      failure: "biometric_changed",
      biometric: { available: true, saved: false },
    })
  })
  it("shows the fingerprint wait while the prompt is up", async () => {
    const { backend, biometrics } = withTouchId(true)
    const prompt = deferred<VaultState>()
    biometrics.unlock.mockReturnValueOnce(prompt.promise)
    const controller = new VaultController(backend)
    const pending = controller.ensure()
    await settle()
    expect(controller.snapshot()).toMatchObject({ busy: true, fingerprint: true })
    prompt.resolve("unlocked")
    expect(await pending).toBe(true)
  })
})
describe("a short password and the recovery code", () => {
  it("[VAULTSCREEN-003|test|short-setup] asks for the code where the gateway needs one, then sets up", async () => {
    const backend = source("unconfigured")
    const controller = new VaultController(backend)
    const pending = controller.ensure()
    await settle()
    vi.mocked(backend.setup).mockRejectedValueOnce(
      new VaultRefusal("vault_recovery_code_needed"),
    )
    await controller.submit("7391")
    expect(controller.snapshot()).toEqual({
      kind: "setup",
      busy: false,
      needsCode: true,
      standing: standingAt("unconfigured"),
    })
    vi.mocked(backend.status).mockClear()
    controller.refreshPending()
    expect(backend.status).not.toHaveBeenCalled()
    await controller.submit("7391")
    expect(await pending).toBe(true)
  })
  it("[VAULTSCREEN-006|test|unlock-with-code] opens with the code, then sets a new password and opens with it", async () => {
    const backend = source("locked")
    const controller = new VaultController(backend)
    const pending = controller.ensure()
    await settle()
    controller.use("code")
    await controller.submitCode("synthetic code")
    expect(controller.snapshot()).toMatchObject({ kind: "new-password", busy: false })
    vi.mocked(backend.changePassphrase).mockRejectedValueOnce(
      new VaultRefusal("vault_passphrase_policy"),
    )
    vi.mocked(backend.status).mockResolvedValueOnce(standingAt("unlocked"))
    await controller.submitNew("1234")
    expect(controller.snapshot()).toMatchObject({
      kind: "new-password",
      failure: "vault_passphrase_policy",
    })
    await controller.submitNew("8046")
    expect(backend.unlock).toHaveBeenCalledWith("8046")
    expect(await pending).toBe(true)
  })
  it("[VAULTSCREEN-006|test|new-password-later] stays open when the new password is put off", async () => {
    const controller = new VaultController(source("locked"))
    const pending = controller.ensure()
    await settle()
    controller.use("code")
    await controller.submitCode("synthetic code")
    controller.cancel()
    expect(await pending).toBe(true)
  })
  it("asks for the password again when the change of it was not confirmed", async () => {
    const backend = source("locked")
    const controller = new VaultController(backend)
    void controller.ensure()
    await settle()
    controller.use("code")
    await controller.submitCode("synthetic code")
    vi.mocked(backend.changePassphrase).mockRejectedValueOnce(
      new VaultRefusal("vault_change_not_confirmed"),
    )
    await controller.submitNew("8046")
    expect(backend.unlock).not.toHaveBeenCalled()
    expect(controller.snapshot()).toMatchObject({
      kind: "unlock",
      way: "password",
      failure: "vault_change_not_confirmed",
    })
  })
  it("[VAULTSCREEN-006|test|gone-while-changing] leaves the vault locked when its window goes away during the change", async () => {
    const backend = source("locked")
    const controller = new VaultController(backend)
    const pending = controller.ensure()
    await settle()
    controller.use("code")
    await controller.submitCode("synthetic code")
    let changed = (_state: "locked") => {}
    vi.mocked(backend.changePassphrase).mockReturnValueOnce(
      new Promise((resolve) => (changed = resolve)),
    )
    const submitted = controller.submitNew("8046")
    controller.dispose()
    changed("locked")
    await submitted
    expect(await pending).toBe(false)
    expect(backend.unlock).not.toHaveBeenCalled()
  })
  it("[VAULTSCREEN-006|test|key-missing] goes to the code when this computer's key is gone", async () => {
    const backend = source("locked")
    const controller = new VaultController(backend)
    void controller.ensure()
    await settle()
    vi.mocked(backend.unlock).mockRejectedValueOnce(
      new VaultRefusal("vault_device_key_missing"),
    )
    await controller.submit("7391")
    expect(controller.snapshot()).toMatchObject({
      kind: "unlock",
      way: "code",
      failure: "vault_device_key_missing",
    })
    controller.use("password")
    expect(controller.snapshot()).toMatchObject({ way: "password", failure: undefined })
  })
  it("[VAULTSCREEN-005|test|code-during-wait] keeps the wait the gateway named and still takes a code", async () => {
    const backend = source("locked")
    const controller = new VaultController(backend)
    const pending = controller.ensure()
    await settle()
    vi.mocked(backend.unlock).mockRejectedValueOnce(new VaultRefusal("vault_cooldown"))
    vi.mocked(backend.status).mockResolvedValueOnce(
      standingAt("locked", { retryAfterSeconds: 24 }),
    )
    await controller.submit("0000")
    expect(controller.snapshot()).toMatchObject({
      failure: "vault_cooldown",
      standing: { retryAfterSeconds: 24 },
    })
    controller.use("code")
    await controller.submitCode("synthetic code")
    controller.cancel()
    expect(await pending).toBe(true)
  })
})
