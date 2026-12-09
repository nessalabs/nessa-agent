import assert from "node:assert/strict"
import { gateway, person, story, waitFor } from "../../src/index.ts"
import { startFakeAwsAccount } from "../fake-aws-account.ts"
import { openDevicesView, showTasksView } from "../hosted-window.ts"

const UI_TIMEOUT_MS = 30_000
const STAGE_TIMEOUT_MS = 60_000
const ADMIN_EMAIL = "admin@eval.example"
const GATEWAY_DOMAIN = "nessa.eval.example"

export default story(
  {
    rule: "AWSDEP-017",
    scenario: "aws-setup-wizard-and-retry",
    needs: ["world.local", "world.window.chromium"],
    world: {
      gateway: gateway.local(),
      people: { owner: person({ role: "owner" }) },
    },
  },
  async ({ world, people, abort }) => {
    const aws = await startFakeAwsAccount(abort)
    try {
      await world.server.restart({ env: aws.environment() })

      const window = await people.owner.window()
      try {
        const page = window.page
        const awsPage = page.locator('[data-devices-page="add-aws"]')

        await openDevicesView(page)
        await page.locator('[data-devices-action="add"]').click({ timeout: 15_000 })
        await page.locator('[data-devices-kind="aws"]').waitFor({ timeout: 15_000 })
        await page.locator('[data-devices-kind="aws"]').click()

        await waitFor(
          async () =>
            (await awsPage.count()) > 0 &&
            (await awsPage.getAttribute("data-aws-page")) === "account",
          (ready) => ready,
          AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
          "AWS setup account step to open",
        )

        const bare = page.locator('[data-aws-profile="bare"]')
        await bare.waitFor({ timeout: 15_000 })
        const evalProfile = page.locator(`[data-aws-profile="${aws.profile}"]`)
        await evalProfile.waitFor({ timeout: 15_000 })
        await evalProfile.click()
        await page.locator('[data-aws-field="region"]').fill(aws.region)
        await page.locator('[data-aws-action="continue"]').click()

        await waitFor(
          async () =>
            (await awsPage.count()) > 0 &&
            (await awsPage.getAttribute("data-aws-page")) === "name",
          (ready) => ready,
          AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
          "AWS setup name step to open",
        )

        await page.locator('[data-aws-field="gateway-address"]').fill(GATEWAY_DOMAIN)
        await page.locator('[data-aws-field="admin-email"]').fill(ADMIN_EMAIL)
        await page.locator('[data-aws-action="plan"]').click()

        await waitFor(
          async () =>
            (await awsPage.count()) > 0 &&
            (await awsPage.getAttribute("data-aws-page")) === "review",
          (ready) => ready,
          AbortSignal.any([abort, AbortSignal.timeout(STAGE_TIMEOUT_MS)]),
          "AWS setup review step to open",
        )

        const changes = page.locator("[data-aws-changes] [data-aws-part]")
        await waitFor(
          async () => (await changes.count()) > 0,
          (shown) => shown,
          AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
          "planned AWS changes to list",
        )

        await aws.failNext(1, "simulated CloudFormation failure")
        await page.locator('[data-aws-action="approve"]').click()

        await waitFor(
          async () =>
            (await awsPage.count()) > 0 &&
            (await awsPage.getAttribute("data-aws-page")) === "failed",
          (failed) => failed,
          AbortSignal.any([abort, AbortSignal.timeout(STAGE_TIMEOUT_MS)]),
          "AWS setup to show failure after injected CloudFormation error",
        )

        await page.locator('[data-aws-action="again"]').click()
        await waitFor(
          async () =>
            (await awsPage.count()) > 0 &&
            (await awsPage.getAttribute("data-aws-page")) === "done",
          (done) => done,
          AbortSignal.any([abort, AbortSignal.timeout(STAGE_TIMEOUT_MS)]),
          "AWS setup retry to complete",
        )

        const addressText = (await page.locator("[data-aws-address]").textContent()) ?? ""
        assert.ok(
          addressText.includes(GATEWAY_DOMAIN),
          `completed AWS setup shows address ${addressText}`,
        )

        const fakeState = await aws.state()
        assert.ok(
          Object.keys(fakeState).length > 0,
          "fake CloudFormation recorded the deployed stack",
        )

        await showTasksView(page)
      } finally {
        await window.close()
      }
    } finally {
      await aws.close()
    }
  },
)
