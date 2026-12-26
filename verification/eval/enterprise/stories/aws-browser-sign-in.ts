import assert from "node:assert/strict"
import { readdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, person, story, waitFor } from "../../src/index.ts"
import { AWS_PROFILE, startFakeAwsAccount } from "../fake-aws-account.ts"
import { openDevicesView, showTasksView } from "../hosted-window.ts"

const STEP_TIMEOUT_MS = 20_000
const SIGN_IN_REGION = "us-west-2"

function recordedSignIns(folder: string): string {
  return readdirSync(folder, { recursive: true })
    .map(String)
    .filter((entry) => entry.endsWith(join("aws-setup-audit", "sign-ins.jsonl")))
    .map((entry) => readFileSync(join(folder, entry), "utf8"))
    .join("")
}

export default story(
  {
    rule: "AWSSIGN-001",
    scenario: "signing-in-with-the-browser-leaves-a-profile-that-works",
    needs: ["world.local", "world.window.chromium"],
    world: {
      gateway: gateway.local(),
      people: { owner: person({ role: "owner" }) },
    },
  },
  async ({ world, people, abort }) => {
    const account = await startFakeAwsAccount(abort)
    try {
      await world.server.restart({ env: account.environment() })
      assert.ok(world.gateway, "world has a gateway")
      const owner = await people.owner.client()
      const aws = owner.machines
      const reaches = async (step: string) => {
        const view = await waitFor(
          async () => {
            const current = (await aws.getAwsSignIn()).signIn
            return current?.step === step ? current : null
          },
          (found) => found !== null,
          AbortSignal.any([abort, AbortSignal.timeout(STEP_TIMEOUT_MS)]),
          `the AWS sign-in to be ${step}`,
        )
        assert.ok(view)
        return view
      }

      const before = await aws.listAwsSetupProfiles()
      assert.equal(
        before.items.some((each) => each.kind === "console"),
        false,
      )
      await aws.beginAwsSignIn({ region: SIGN_IN_REGION })
      const waiting = await reaches("waiting")
      assert.ok(waiting.url)
      const came = await fetch(waiting.url, { signal: abort })
      assert.equal(came.ok, true)
      const done = await reaches("done")
      assert.ok(done.profile)

      const signedIn = (await aws.listAwsSetupProfiles()).items.find(
        (each) => each.name === done.profile,
      )
      assert.equal(signedIn?.kind, "console")
      assert.equal(signedIn?.region, SIGN_IN_REGION)
      assert.match(signedIn?.account ?? "", /^\d{12}$/)
      assert.ok(signedIn?.identity)

      const records = recordedSignIns(world.gateway.directory)
      assert.match(records, /"stage":"saving"/)
      assert.match(records, /"stage":"saved"/)
      assert.doesNotMatch(records, /secret|refreshToken|sessionToken/i)

      const window = await people.owner.window()
      try {
        const page = window.page
        await openDevicesView(page, abort)
        await page.locator('[data-devices-action="add"]').click()
        await page.locator('[data-devices-add="cloud"]').click()
        await page.locator('[data-devices-add-cloud="aws"]').click()
        const row = page.locator(`[data-aws-profile="${done.profile}"]`)
        await row.waitFor({ timeout: STEP_TIMEOUT_MS })
        assert.match(await row.innerText(), new RegExp(signedIn?.account ?? "none"))
        await page.locator(`[data-aws-profile="${AWS_PROFILE}"]`).waitFor()
        await row.click()
        await page
          .locator('[data-devices-page="add-aws"][data-aws-page="create"]')
          .waitFor({ timeout: STEP_TIMEOUT_MS })
        const { setup } = await aws.getAwsSetup()
        assert.equal(setup?.profile, done.profile)
        assert.equal(setup?.trouble, undefined)
        if (setup) await aws.closeAwsSetup({ setup: setup.setup })
      } finally {
        await showTasksView(window.page).catch(() => {})
        await window.close()
      }
    } finally {
      await account.close()
    }
  },
)
