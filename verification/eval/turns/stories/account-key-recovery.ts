import assert from "node:assert/strict"
import { readdirSync, readFileSync, rmSync } from "node:fs"
import { join } from "node:path"
import { gateway, story, waitFor } from "../../src/index.ts"
import { pretendAccountCloud } from "../../desktop/pretend-account-cloud.ts"
import { walkThroughSignIn } from "../../desktop/sign-in-answer.ts"

const PASSPHRASE = "eval account key vault passphrase"
const DATABASE = "account-key.db"

async function refusal(call: Promise<unknown>): Promise<string | undefined> {
  const { NessaAccountKeyError } = await import("@nessa/client/internal")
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
    const cloud = await pretendAccountCloud(world.server.directory)
    const restarted = async () => {
      await world.server.restart({ env: { NESSA_CLOUD_APP: cloud.config } })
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
      await walkThroughSignIn(signIn.url)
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
      const forgets = async () => {
        const databases = filesNamed(DATABASE)
        assert.ok(databases.length > 0)
        for (const path of databases) rmSync(path, { force: true })
        owner = await restarted()
        await owner.vault.unlock(PASSPHRASE)
        assert.equal((await owner.accountKey.status()).state, "missing")
      }
      const getsReady = () =>
        waitFor(
          () => owner.accountKey.status(),
          (status) => status.state === "ready" && status.newCodeWaiting === undefined,
          abort,
          "the gateway to finish by itself",
        )
      await forgets()
      const wrong = "AAAA-BBBB-CCCC-DDDD-EEEE-FFFF-GGGG"
      assert.equal(
        await refusal(
          owner.accountKey.recover({ requestId: "wrong", recoveryCode: wrong }),
        ),
        "recovery_code_wrong",
      )
      await owner.accountKey.recover({ requestId: "back", recoveryCode: code })
      await getsReady()

      const next = (await owner.vault.makeRecoveryCode()).code
      await owner.vault.confirmRecoveryCode(next)
      assert.equal((await owner.accountKey.status()).newCodeWaiting, true)
      const replaces = (requestId: string, old: string) =>
        owner.accountKey.replaceCode({ requestId, code: old })
      assert.equal(await refusal(replaces("mistyped", next)), "recovery_code_wrong")
      await replaces("replace", code)
      await getsReady()
      const thisDevice = (await owner.accountKey.devices()).devices[0]
      assert.ok(thisDevice !== undefined)
      assert.equal(
        await refusal(
          owner.accountKey.removeDevice({
            requestId: "last",
            deviceId: thisDevice.deviceId,
          }),
        ),
        "last_device",
      )

      await owner.vault.lock()
      await forgets()
      const recovers = (requestId: string, recoveryCode: string) =>
        owner.accountKey.recover({ requestId, recoveryCode })
      assert.equal(await refusal(recovers("old-code", code)), "recovery_code_wrong")
      await recovers("new-code", next)
      await getsReady()

      const history = filesNamed("audit/account-key/").map((path) =>
        readFileSync(path, "utf8"),
      )
      assert.ok(history.some((text) => text.includes('"make-account-key"')))
      assert.ok(history.some((text) => text.includes('"recover"')))
      assert.ok(history.some((text) => text.includes('"replace-recovery-code"')))
      for (const text of [...history, ...cloud.bodies]) {
        assert.ok(!text.includes(cloud.token()))
        assert.ok(!text.includes(code) && !text.includes(next))
      }
    } finally {
      await cloud.close()
    }
  },
)
