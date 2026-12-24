import assert from "node:assert/strict"
import { readdirSync } from "node:fs"
import { setTimeout as pause } from "node:timers/promises"
import { gateway, story, waitFor } from "../../src/index.ts"
import { startPersonalCloud } from "../../desktop/personal-cloud.ts"
import { walkThroughSignIn } from "../../desktop/sign-in-answer.ts"

const PASSPHRASE = "eval signed out midway passphrase"
const STILL_WAITING_MS = 500

export default story(
  {
    rule: "KEYRUN-013",
    scenario: "signing-out-waits-for-a-key-being-made",
    needs: ["world.local"],
    world: { gateway: gateway.local() },
  },
  async ({ world, people, abort }) => {
    const cloud = await startPersonalCloud()
    const records = (end: string) =>
      readdirSync(world.server.directory, { recursive: true, encoding: "utf8" }).filter(
        (path) =>
          path.replaceAll("\\", "/").includes("audit/account-key/") && path.endsWith(end),
      )
    try {
      const config = cloud.writeConfig(world.server.directory)
      await world.server.restart({ env: { NESSA_CLOUD_APP: config } })
      const owner = await people.owner.client()
      const signsIn = async () => {
        const { signIn } = await owner.calls.cloud.signIn()
        assert.ok(signIn?.url !== undefined)
        await walkThroughSignIn(signIn.url)
        await waitFor(
          () => owner.calls.cloud.getStatus(),
          (status) => status.state === "connected",
          abort,
          "the pretend Nessa Cloud to be connected",
        )
      }
      await owner.calls.account.createVault({ passphrase: PASSPHRASE })
      await signsIn()
      const { code } = await owner.calls.account.createVaultRecoveryCode()
      await owner.calls.account.confirmVaultRecoveryCode({ code })

      const save = cloud.keys.holdsNextSave()
      const making = owner.calls.cloud.createAccountKey({}, { requestId: "make" }).then(
        () => "made",
        (cause: unknown) => String(cause),
      )
      await save.arrived
      let isSignedOut = false
      const leaving = owner.calls.cloud.disconnect().then(() => {
        isSignedOut = true
      })
      await pause(STILL_WAITING_MS, undefined, { signal: abort })
      assert.ok(!isSignedOut, "signing out waits for the key that is being saved")
      await assert.rejects(
        owner.calls.cloud.getAccountKeyStatus(),
        /nessa_cloud_not_connected/,
      )
      save.release()
      const answer = await making
      await leaving

      assert.equal((await owner.calls.cloud.getStatus()).state, "disconnected")
      assert.equal(cloud.keys.bodies.length, 1)
      assert.ok(answer === "made" || answer.includes("nessa_cloud_not_connected"), answer)
      assert.ok(records("-ended.json").length > 0)
      assert.equal(records("-ended.json").length, records("-requested.json").length)

      await signsIn()
      assert.equal((await owner.calls.cloud.getAccountKeyStatus()).state, "ready")
    } finally {
      await cloud.close()
    }
  },
)
