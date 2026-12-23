import assert from "node:assert/strict"
import { readdirSync } from "node:fs"
import type { CheckContext, WindowEngine } from "../src/api.ts"
import { waitFor } from "../src/index.ts"
import { openSettingsTab } from "../src/window-settings.ts"
import { startPersonalCloud } from "./personal-cloud.ts"
import { walkThroughSignIn } from "./sign-in-answer.ts"
import { sameAsk } from "../src/client-steps.ts"

const PASSPHRASE = "eval two admins passphrase"
const STEP_MS = 20_000

export async function anotherAdminsCloud(
  engine: WindowEngine,
  { world, people, abort }: Pick<CheckContext, "world" | "people" | "abort">,
) {
  const cloud = await startPersonalCloud()
  const within = () => AbortSignal.any([abort, AbortSignal.timeout(STEP_MS)])
  try {
    const config = cloud.writeConfig(world.server.directory)
    await world.server.restart({ env: { NESSA_CLOUD_APP: config } })
    const owner = await people.owner.client()
    await owner.calls.account.createVault({ passphrase: PASSPHRASE })
    const { signIn } = await owner.calls.cloud.signIn()
    assert.ok(signIn?.url !== undefined, "the person who signs in gets the address")

    const { page, errors, close } = await people.owner.window(engine)
    try {
      await openSettingsTab(page, abort, "Connections", "Accounts")
      const row = page.locator('[data-setting="nessa-cloud"]')
      await page.locator('[data-nessa-cloud="cancel"]').waitFor({ timeout: STEP_MS })
      assert.equal(await page.locator('[data-nessa-cloud="open-again"]').count(), 0)
      const other = await people.owner.app()
      const seen = await other.calls.cloud.getStatus()
      assert.equal(seen.signIn?.state, "waiting")
      assert.equal(seen.signIn?.url, undefined)

      await walkThroughSignIn(signIn.url)
      await waitFor(
        () => row.innerText(),
        (text) => text.includes("Connected as"),
        within(),
        "the other admin's row to say who is connected",
      )

      const only = page.getByText("Only the person who signed in here can sync.")
      await only.first().waitFor({ timeout: STEP_MS })
      const asked = { requestId: "adas", on: true }
      await assert.rejects(other.calls.cloud.setCopy(...sameAsk(asked)))
      await assert.rejects(
        other.calls.cloud.createAccountKey({}, { requestId: "adas-key" }),
      )
      assert.equal((await owner.calls.cloud.getCopyStatus()).state, "off")
      assert.ok(!cloud.copies.calls.some((call) => call.startsWith("POST")))
      const kept = readdirSync(world.server.directory, {
        recursive: true,
        encoding: "utf8",
      })
      assert.ok(kept.some((path) => /account-key-operation_.*-ended\.json$/.test(path)))
      assert.deepEqual(errors(), [])
    } finally {
      await close()
    }
  } finally {
    await cloud.close()
  }
}
