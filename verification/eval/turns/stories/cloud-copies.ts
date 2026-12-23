import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { startPersonalCloud } from "../../desktop/personal-cloud.ts"
import { walkThroughSignIn } from "../../desktop/sign-in-answer.ts"

const PASSPHRASE = "eval cloud copies vault passphrase"

async function refusal(call: Promise<unknown>): Promise<string | undefined> {
  const { NessaCopiesError } = await import("@nessa/client")
  return call.then(
    () => assert.fail("the copies must refuse"),
    (cause: unknown) => {
      assert.ok(cause instanceof NessaCopiesError, String(cause))
      return cause.refusal
    },
  )
}

export default story(
  {
    rule: "COPY-018",
    scenario: "turned-on-kept-and-signed-out",
    needs: ["world.local"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const cloud = await startPersonalCloud()
    const config = cloud.writeConfig(world.server.directory)
    const restarted = async () => {
      await world.server.restart({ env: { NESSA_CLOUD_APP: config } })
      return people.owner.client()
    }
    type Owner = Awaited<ReturnType<typeof restarted>>
    const signsIn = async (owner: Owner) => {
      const { signIn } = await owner.nessaCloud.signIn()
      assert.ok(signIn?.url !== undefined)
      await walkThroughSignIn(signIn.url)
      await waitFor(
        () => owner.nessaCloud.status(),
        (status) => status.state === "connected",
        abort,
        "the pretend Nessa Cloud to be connected",
      )
    }
    const settles = (owner: Owner, state: string) =>
      waitFor(
        () => owner.copies.status(),
        (status) => status.state === state,
        abort,
        `the copies to be ${state}`,
      )

    try {
      let owner = await restarted()
      const on = { requestId: "on", on: true }
      assert.equal(await refusal(owner.copies.set(on)), "vault_locked")
      await owner.vault.setup(PASSPHRASE)
      assert.equal(await refusal(owner.copies.set(on)), "nessa_cloud_not_connected")
      await signsIn(owner)
      assert.equal(await refusal(owner.copies.set(on)), "account_key_missing")
      const { code } = await owner.vault.makeRecoveryCode()
      await owner.vault.confirmRecoveryCode(code)
      await owner.accountKey.create({ requestId: "make" })
      assert.equal((await owner.copies.status()).state, "off")
      assert.deepEqual(
        cloud.copies.calls.filter((call) => call.startsWith("POST")),
        [],
      )

      cloud.copies.isAway = true
      await owner.copies.set(on)
      await settles(owner, "waiting")
      cloud.copies.isAway = false
      await settles(owner, "up_to_date")
      assert.ok(cloud.copies.isOpen)

      owner = await restarted()
      await owner.vault.unlock(PASSPHRASE)
      await settles(owner, "up_to_date")
      assert.deepEqual((await owner.copies.computers()).computers, [])
      const missing = "00000000000000000000000000000001"
      assert.deepEqual((await owner.copies.find([missing])).copies, [])

      await owner.nessaCloud.disconnect()
      assert.ok(!cloud.copies.isOpen)
      assert.equal((await owner.copies.status()).state, "off")
      const sent = cloud.copies.calls.length
      assert.equal(await refusal(owner.copies.computers()), "nessa_cloud_not_connected")
      assert.equal(cloud.copies.calls.length, sent)

      await signsIn(owner)
      await owner.accountKey.status()
      assert.equal((await owner.copies.status()).state, "off")
      assert.ok(!cloud.copies.isOpen)
    } finally {
      await cloud.close()
    }
  },
)
