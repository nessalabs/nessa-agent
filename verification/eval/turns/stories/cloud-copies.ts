import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { startPersonalCloud } from "../../desktop/personal-cloud.ts"
import { walkThroughSignIn } from "../../desktop/sign-in-answer.ts"
import { sameAsk } from "../../src/client-steps.ts"

const PASSPHRASE = "eval cloud copies vault passphrase"

type Line = {
  readonly event: string
  readonly by?: string
  readonly details?: { readonly cause?: string }
}

function toldOfCopies(namespace: string): Line[] {
  return readFileSync(join(namespace, "logs", "runs.log"), "utf8")
    .trimEnd()
    .split("\n")
    .map((line) => JSON.parse(line) as Line)
    .filter(({ event }) => event.startsWith("copies."))
}

async function refusal(call: Promise<unknown>): Promise<string | undefined> {
  const { Refusal } = await import("@nessa/client/internal")
  return call.then(
    () => assert.fail("the copies must refuse"),
    (cause: unknown) => {
      assert.ok(cause instanceof Refusal, String(cause))
      return cause.code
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
    const settles = (owner: Owner, state: string) =>
      waitFor(
        () => owner.calls.cloud.getCopyStatus(),
        (status) => status.state === state,
        abort,
        `the copies to be ${state}`,
      )

    try {
      let owner = await restarted()
      const on = { requestId: "on", on: true }
      assert.equal(
        await refusal(owner.calls.cloud.setCopy(...sameAsk(on))),
        "vault_locked",
      )
      await owner.calls.account.createVault({ passphrase: PASSPHRASE })
      assert.equal(
        await refusal(owner.calls.cloud.setCopy(...sameAsk(on))),
        "nessa_cloud_not_connected",
      )
      await signsIn(owner)
      assert.equal(
        await refusal(owner.calls.cloud.setCopy(...sameAsk(on))),
        "account_key_missing",
      )
      const { code } = await owner.calls.account.createVaultRecoveryCode()
      await owner.calls.account.confirmVaultRecoveryCode({ code })
      await owner.calls.cloud.createAccountKey({}, { requestId: "make" })
      assert.equal((await owner.calls.cloud.getCopyStatus()).state, "off")
      assert.deepEqual(
        cloud.copies.calls.filter((call) => call.startsWith("POST")),
        [],
      )

      cloud.copies.isAway = true
      await owner.calls.cloud.setCopy(...sameAsk(on))
      await settles(owner, "waiting")
      cloud.copies.isAway = false
      await settles(owner, "up_to_date")
      assert.ok(cloud.copies.isOpen)

      owner = await restarted()
      await owner.calls.account.unlockVault({ passphrase: PASSPHRASE })
      await settles(owner, "up_to_date")
      assert.deepEqual((await owner.calls.cloud.listCopyComputers()).computers, [])
      const missing = "00000000000000000000000000000001"
      assert.deepEqual(
        (await owner.calls.cloud.findCopies({ artifactIds: [missing] })).copies,
        [],
      )

      await owner.calls.cloud.disconnect()
      assert.ok(!cloud.copies.isOpen)
      assert.equal((await owner.calls.cloud.getCopyStatus()).state, "off")
      const told = await waitFor(
        () => toldOfCopies(world.server.namespace),
        (lines) => lines.some(({ event }) => event === "copies.stopped"),
        abort,
        "the end of the copies to be in the records",
      )
      const refused = "copies.change_refused"
      assert.deepEqual(
        told
          .filter(({ event }) => event !== "copies.step_failed")
          .map(({ event, by, details }) => [event, by, details?.cause]),
        [
          [refused, "copies.set", "vault_locked"],
          [refused, "copies.set", "not_connected"],
          [refused, "copies.set", "account_key_missing"],
          ["copies.starting", "copies.set", "asked"],
          ["copies.started", "copies", "cloud_answered"],
          ["copies.stopping", "nessaCloud.disconnect", "signed_out"],
          ["copies.stopped", "nessaCloud.disconnect", "cloud_answered"],
        ],
      )
      assert.deepEqual(
        told.filter(({ event }) => event === "copies.step_failed").map(({ by }) => by),
        ["copies"],
      )
      const sent = cloud.copies.calls.length
      assert.equal(
        await refusal(owner.calls.cloud.listCopyComputers()),
        "nessa_cloud_not_connected",
      )
      assert.equal(cloud.copies.calls.length, sent)

      await signsIn(owner)
      await owner.calls.cloud.getAccountKeyStatus()
      assert.equal((await owner.calls.cloud.getCopyStatus()).state, "off")
      assert.ok(!cloud.copies.isOpen)
    } finally {
      await cloud.close()
    }
  },
)
