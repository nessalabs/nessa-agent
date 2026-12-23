import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { refusal } from "../conversations.ts"
import { hostWindow, settledApps, sheetCoveredBy } from "../pages/apps.ts"

const CREATE_APP_KIND = '[data-setting="create-app"] [data-create-app-kind]'

export default story(
  {
    rule: "PLUGIN-004",
    scenario: "sheet-writes-each-owner",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const owner = await people.owner.client()
    const { window, host } = await hostWindow(people.owner, abort)
    const { page } = window
    const appId = `sheet-${randomUUID().slice(0, 8)}`

    await page.locator(CREATE_APP_KIND).first().click()
    await page.getByRole("menuitemradio", { name: /node/i }).first().click()
    await page.locator("[data-create-app-id]").fill(appId)
    await page.locator("[data-create-app]").click()

    const sheet = page.locator(`[data-setup-sheet="${appId}"]`)
    await sheet.waitFor()
    assert.deepEqual(
      await sheetCoveredBy(page, appId),
      [],
      "the sheet is drawn over Settings",
    )
    assert.equal(
      await sheet.locator('[data-setup-trust="local"]').innerText(),
      "Local app · not checked by Nessa",
    )
    assert.equal(
      await sheet.locator('[data-setup-critical="localCode"]').count(),
      1,
      "running its program is a red card of its own",
    )
    await sheet.locator('[data-setup-ask="chats.change"] [role="switch"]').click()
    await sheet.locator('[data-setup-ask="localCode"] [role="switch"]').click()
    const digest = await sheet.getAttribute("data-setup-digest")
    await sheet.locator("[data-setup-accept]").click()
    await sheet.waitFor({ state: "detached" })
    await settledApps(page, abort, `Set up ${appId}`)

    const told = await waitFor(
      () => host.asked(),
      (seen) => seen.appConfirms.some((each) => each.appId === appId),
      abort,
      "the host to be told what was set up",
    )
    assert.deepEqual(
      told.appConfirms.filter((each) => each.appId === appId),
      [{ appId, digest, accepted: [] }],
      "the computer is told only what was left on",
    )
    const installed = await waitFor(
      () => owner.apps.installed(),
      (apps) => apps.find((app) => app.appId === appId)?.setup?.step === "live",
      abort,
      "the app's setup to reach live",
    )
    const setup = installed.find((app) => app.appId === appId)?.setup
    assert.ok(setup?.projectId, "setup made the app's own project")
    assert.equal(
      await refusal(owner.apps.issueCredential(appId, randomUUID())),
      "app_requests_nothing",
      "what was turned off on the sheet is not issued",
    )
    assert.deepEqual(window.errors(), [])
  },
)
