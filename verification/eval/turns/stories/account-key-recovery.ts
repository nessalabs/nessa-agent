import assert from "node:assert/strict"
import { readdirSync, readFileSync, rmSync } from "node:fs"
import { join } from "node:path"
import { gateway, story, waitFor } from "../../src/index.ts"
import { PretendNessaCloud } from "../../desktop/pretend-nessa-cloud.ts"

const PASSPHRASE = "eval account key vault passphrase"
const ACCOUNT = "user_eval_account_key"
const DATABASE = "account-key.db"

async function refusal(call: Promise<unknown>): Promise<string | undefined> {
  const { NessaAccountKeyError } = await import("@nessa/client")
  return call.then(
    () => assert.fail("the account key must refuse"),
    (cause: unknown) => {
      assert.ok(cause instanceof NessaAccountKeyError, String(cause))
      return cause.refusal
    },
  )
}

export default story(
  {
    rule: "KEYRUN-011",
    scenario: "made-kept-and-recovered",
    needs: ["world.local"],
    world: { gateway: gateway.local() },
  },
  async ({ world, people, abort }) => {
    const cloud = await PretendNessaCloud.open(ACCOUNT)
    const config = cloud.config(world.server.directory)
    const restarted = async () => {
      await world.server.restart({ env: { NESSA_CLOUD_APP: config } })
      return people.owner.client()
    }
    const filesNamed = (part: string) =>
      readdirSync(world.server.directory, { recursive: true, encoding: "utf8" })
        .filter((entry) => entry.replaceAll("\\", "/").includes(part))
        .map((entry) => join(world.server.directory, entry))

    try {
      let owner = await restarted()
      assert.equal(await refusal(owner.accountKey.status()), "vault_locked")
      await owner.vault.setup(PASSPHRASE)
      assert.equal(await refusal(owner.accountKey.status()), "nessa_cloud_not_connected")

      const { signIn } = await owner.nessaCloud.signIn()
      assert.ok(signIn?.url !== undefined)
      assert.equal((await fetch(signIn.url)).status, 200)
      await waitFor(
        () => owner.nessaCloud.status(),
        (status) => {
          assert.notEqual(status.signIn?.state, "failed")
          return status.state === "connected"
        },
        abort,
        "the pretend Nessa Cloud to be connected",
      )
      assert.deepEqual(await owner.accountKey.status(), {
        state: "none",
        serverAccess: false,
      })
      assert.equal(
        await refusal(owner.accountKey.create({ requestId: "too-early" })),
        "recovery_code_missing",
      )

      const { code } = await owner.vault.makeRecoveryCode()
      await owner.vault.confirmRecoveryCode(code)
      const made = await owner.accountKey.create({ requestId: "make" })
      assert.equal(made.status.state, "ready")
      const { devices } = await owner.accountKey.devices()
      assert.deepEqual(
        devices.map((device) => device.thisDevice),
        [true],
      )

      owner = await restarted()
      assert.equal(await refusal(owner.accountKey.status()), "vault_locked")
      await owner.vault.unlock(PASSPHRASE)
      assert.equal((await owner.accountKey.status()).state, "ready")
      assert.equal(
        await refusal(
          owner.accountKey.setServerAccess({
            requestId: "servers",
            on: true,
            confirmed: false,
          }),
        ),
        "not_confirmed",
      )

      await owner.vault.lock()
      const databases = filesNamed(DATABASE)
      assert.ok(databases.length > 0)
      for (const path of databases) rmSync(path, { force: true })
      owner = await restarted()
      await owner.vault.unlock(PASSPHRASE)
      assert.equal((await owner.accountKey.status()).state, "missing")
      const wrong = "AAAA-BBBB-CCCC-DDDD-EEEE-FFFF-GGGG"
      assert.equal(
        await refusal(
          owner.accountKey.recover({ requestId: "wrong", recoveryCode: wrong }),
        ),
        "recovery_code_wrong",
      )
      await owner.accountKey.recover({ requestId: "back", recoveryCode: code })
      await waitFor(
        () => owner.accountKey.status(),
        (status) => status.state === "ready",
        abort,
        "the gateway to finish getting back in by itself",
      )

      const history = filesNamed("audit/account-key/").map((path) =>
        readFileSync(path, "utf8"),
      )
      assert.ok(history.some((text) => text.includes('"make-account-key"')))
      assert.ok(history.some((text) => text.includes('"recover"')))
      for (const text of [...history, ...cloud.keys.bodies]) {
        assert.ok(!text.includes(cloud.accountToken) && !text.includes(code))
      }
    } finally {
      await cloud.close()
    }
  },
)
