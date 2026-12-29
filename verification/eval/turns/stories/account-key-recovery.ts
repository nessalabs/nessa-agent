import assert from "node:assert/strict"
import { readdirSync, readFileSync, rmSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { pretendAccountCloud } from "../../desktop/pretend-account-cloud.ts"
import { walkThroughSignIn } from "../../desktop/sign-in-answer.ts"

const PASSPHRASE = "eval account key vault passphrase"
const DATABASE = "account-key.db"

async function refusal(call: Promise<unknown>): Promise<string | undefined> {
  const { Refusal } = await import("@nessa/client/internal")
  return call.then(
    () => assert.fail("the account key must refuse"),
    (cause: unknown) => {
      assert.ok(cause instanceof Refusal, String(cause))
      return cause.code
    },
  )
}

export default story(
  {
    rule: "KEYRUN-011",
    scenario: "made-kept-and-recovered",
    needs: ["world.local"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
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
      assert.equal(await refusal(owner.cloud.getAccountKeyStatus()), "vault_locked")
      await owner.account.createVault({ passphrase: PASSPHRASE })
      assert.equal(
        await refusal(owner.cloud.getAccountKeyStatus()),
        "cloud_not_connected",
      )

      const { signIn } = await owner.cloud.signIn()
      assert.ok(signIn?.url !== undefined)
      await walkThroughSignIn(signIn.url)
      await waitFor(
        () => owner.cloud.getStatus(),
        (status) => {
          assert.notEqual(status.signIn?.state, "failed")
          return status.state === "connected"
        },
        abort,
        "the pretend Nessa Cloud to be connected",
      )
      assert.deepEqual(await owner.cloud.getAccountKeyStatus(), {
        state: "none",
        serverAccess: false,
      })
      assert.equal(
        await refusal(owner.cloud.createAccountKey({}, { requestId: "too-early" })),
        "recovery_code_missing",
      )

      const { code } = await owner.account.createVaultRecoveryCode()
      await owner.account.confirmVaultRecoveryCode({ code })
      const made = await owner.cloud.createAccountKey({}, { requestId: "make" })
      assert.equal(made.status.state, "ready")
      const { items: devices } = await owner.cloud.listAccountKeyDevices()
      assert.deepEqual(
        devices.map((device) => device.thisDevice),
        [true],
      )

      owner = await restarted()
      assert.equal(await refusal(owner.cloud.getAccountKeyStatus()), "vault_locked")
      await owner.account.unlockVault({ passphrase: PASSPHRASE })
      assert.equal((await owner.cloud.getAccountKeyStatus()).state, "ready")
      assert.equal(
        await refusal(
          owner.cloud.setAccountKeyServerAccess(
            { on: true, confirmed: false },
            { requestId: "servers" },
          ),
        ),
        "not_confirmed",
      )

      await owner.account.lockVault()
      const forgets = async () => {
        const databases = filesNamed(DATABASE)
        assert.ok(databases.length > 0)
        for (const path of databases) rmSync(path, { force: true })
        owner = await restarted()
        await owner.account.unlockVault({ passphrase: PASSPHRASE })
        assert.equal((await owner.cloud.getAccountKeyStatus()).state, "missing")
      }
      const getsReady = () =>
        waitFor(
          () => owner.cloud.getAccountKeyStatus(),
          (status) => status.state === "ready" && status.newCodeWaiting === undefined,
          abort,
          "the gateway to finish by itself",
        )
      await forgets()
      const wrong = "AAAA-BBBB-CCCC-DDDD-EEEE-FFFF-GGGG"
      assert.equal(
        await refusal(
          owner.cloud.recoverAccountKey({ recoveryCode: wrong }, { requestId: "wrong" }),
        ),
        "recovery_code_wrong",
      )
      await owner.cloud.recoverAccountKey({ recoveryCode: code }, { requestId: "back" })
      await getsReady()

      const next = (await owner.account.createVaultRecoveryCode()).code
      await owner.account.confirmVaultRecoveryCode({ code: next })
      assert.equal((await owner.cloud.getAccountKeyStatus()).newCodeWaiting, true)
      const replaces = (requestId: string, old: string) =>
        owner.cloud.replaceAccountKeyCode({ code: old }, { requestId })
      assert.equal(await refusal(replaces("mistyped", next)), "recovery_code_wrong")
      await replaces("replace", code)
      await getsReady()
      const thisDevice = (await owner.cloud.listAccountKeyDevices()).items[0]
      assert.ok(thisDevice !== undefined)
      assert.equal(
        await refusal(
          owner.cloud.removeAccountKeyDevice(
            { deviceId: thisDevice.deviceId },
            { requestId: "last" },
          ),
        ),
        "last_device",
      )

      await owner.account.lockVault()
      await forgets()
      const recovers = (requestId: string, recoveryCode: string) =>
        owner.cloud.recoverAccountKey({ recoveryCode }, { requestId })
      assert.equal(await refusal(recovers("old-code", code)), "recovery_code_wrong")
      await recovers("new-code", next)
      await getsReady()

      const startsOver = (requestId: string, confirmed: boolean) =>
        owner.cloud.startAccountKeyOver(
          { version: cloud.keys.shared?.version ?? 1, confirmed },
          { requestId },
        )
      assert.equal(await refusal(startsOver("unsure", false)), "not_confirmed")
      assert.equal(await refusal(startsOver("in-already", true)), "account_key_exists")
      await owner.account.lockVault()
      await forgets()
      const before = cloud.keys.shared?.version ?? 0
      await startsOver("over", true)
      await getsReady()
      assert.equal(cloud.keys.shared?.version, before + 1)
      assert.equal((await owner.cloud.listAccountKeyDevices()).items.length, 1)

      const history = filesNamed("audit/account-key/").map((path) =>
        readFileSync(path, "utf8"),
      )
      assert.ok(history.some((text) => text.includes('"make-account-key"')))
      assert.ok(history.some((text) => text.includes('"recover"')))
      assert.ok(history.some((text) => text.includes('"replace-recovery-code"')))
      assert.ok(history.some((text) => text.includes('"start-over"')))
      for (const text of [...history, ...cloud.bodies]) {
        assert.ok(!text.includes(cloud.token()))
        assert.ok(!text.includes(code) && !text.includes(next))
      }
    } finally {
      await cloud.close()
    }
  },
)
