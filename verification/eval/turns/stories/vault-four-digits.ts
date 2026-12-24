import assert from "node:assert/strict"
import { mkdirSync, rmSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story } from "../../src/index.ts"
import contract from "../../../../protocol/defaults/vault-contract.json" with { type: "json" }

const FOUR_DIGITS = "7391"
const NEW_FOUR_DIGITS = "8046"

async function refusal(call: Promise<unknown>): Promise<string | undefined> {
  const { Refusal } = await import("@nessa/client/internal")
  return call.then(
    () => assert.fail("the vault must refuse"),
    (cause: unknown) => {
      assert.ok(cause instanceof Refusal, String(cause))
      return cause.code
    },
  )
}

export default story(
  {
    rule: "VAULTSHORT-013",
    scenario: "four-digits-end-to-end",
    needs: ["world.local", "agent.mock", "fault.keyStore", "clock.warp.monotonic"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex() },
      clock: { kind: "sim", reaches: "gateway" },
    },
  },
  async ({ world, people }) => {
    const keyStore = join(world.controlDir, "key-store")
    const restarted = async () => {
      await world.server.restart()
      return (await people.owner.client()).calls.account
    }

    let vault = (await people.owner.client()).calls.account
    assert.deepEqual(await vault.getVaultStatus(), {
      state: "unconfigured",
      shortPassword: false,
      retryAfterSeconds: 0,
    })
    assert.equal(
      await refusal(vault.createVault({ passphrase: FOUR_DIGITS })),
      "vault_device_key_unavailable",
      "a computer with no key store takes no short password",
    )

    mkdirSync(keyStore)
    vault = await restarted()
    assert.equal((await vault.getVaultStatus()).shortPassword, true)
    assert.equal(
      await refusal(vault.createVault({ passphrase: FOUR_DIGITS })),
      "vault_recovery_code_needed",
      "a short password waits for a saved recovery code",
    )
    const { code } = await vault.createVaultRecoveryCode()
    await vault.confirmVaultRecoveryCode({
      code: code.toLowerCase().replaceAll("-", " "),
    })
    assert.equal(
      await refusal(vault.createVault({ passphrase: "1234" })),
      "vault_passphrase_policy",
      "an obvious code is refused",
    )
    const made = await vault.createVault({ passphrase: FOUR_DIGITS })
    assert.equal(made.state, "unlocked")
    assert.ok(made.recoveryCodeSetAt !== undefined)

    vault = await restarted()
    assert.equal((await vault.getVaultStatus()).state, "locked")
    assert.equal((await vault.unlockVault({ passphrase: FOUR_DIGITS })).state, "unlocked")
    await vault.lockVault()

    for (let tried = 0; tried < contract.failedAttempts; tried += 1)
      assert.equal(
        await refusal(vault.unlockVault({ passphrase: "5827" })),
        "vault_wrong_passphrase",
      )
    vault = await restarted()
    assert.equal(
      await refusal(vault.unlockVault({ passphrase: FOUR_DIGITS })),
      "vault_cooldown",
      "a restart does not end the wait",
    )
    const { retryAfterSeconds } = await vault.getVaultStatus()
    assert.ok(retryAfterSeconds > 0 && retryAfterSeconds <= contract.cooldownSeconds)
    await world.clock.warp("monotonic", retryAfterSeconds * 1000)
    assert.equal((await vault.unlockVault({ passphrase: FOUR_DIGITS })).state, "unlocked")

    rmSync(keyStore, { recursive: true })
    mkdirSync(keyStore)
    vault = await restarted()
    assert.equal(
      await refusal(vault.unlockVault({ passphrase: FOUR_DIGITS })),
      "vault_device_key_missing",
      "copied files do not open without this computer's key",
    )
    assert.equal((await vault.unlockVaultWithRecoveryCode({ code })).state, "unlocked")
    assert.equal(
      (await vault.setVaultPassphrase({ passphrase: NEW_FOUR_DIGITS })).state,
      "locked",
    )
    vault = await restarted()
    assert.equal(
      (await vault.unlockVault({ passphrase: NEW_FOUR_DIGITS })).state,
      "unlocked",
    )
  },
)
