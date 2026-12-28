import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { refusal } from "../conversations.ts"
import {
  hostWindow,
  offerApp,
  pressAdd,
  settledApps,
  sheetCoveredBy,
} from "../pages/apps.ts"

export default story(
  {
    rule: "PLUGIN-004",
    scenario: "sheet-writes-each-owner",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const owner = await people.owner.client()
    const appId = `sheet-${randomUUID().slice(0, 8)}`
    const offered = await offerApp(owner, appId, "node")
    const { window, host } = await hostWindow(people.owner, abort)
    const { page } = window
    await pressAdd(page, appId, offered)

    const sheet = page.locator(`[data-setup-sheet="${appId}"]`)
    await sheet.waitFor()
    assert.deepEqual(
      await sheetCoveredBy(page, appId),
      [],
      "the sheet is drawn over Settings",
    )
    assert.equal(
      await sheet.locator("[data-setup-trust]").innerText(),
      "Approved by your team",
    )
    assert.equal(
      await sheet.locator('[data-setup-critical="localCode"]').count(),
      1,
      "running its program is a red card of its own",
    )
    await sheet.locator('[data-setup-ask="sessions.change"] [role="switch"]').click()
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
      () => owner.plugins.list().then(({ items: apps }) => apps),
      (apps) => apps.find((app) => app.pluginId === appId)?.setup?.step === "live",
      abort,
      "the app's setup to reach live",
    )
    const setup = installed.find((app) => app.pluginId === appId)?.setup
    assert.ok(setup?.projectId, "setup made the app's own project")
    assert.equal(
      await refusal(
        owner.plugins.issueCredential({ pluginId: appId }, { requestId: randomUUID() }),
      ),
      "plugin_requests_nothing",
      "what was turned off on the sheet is not issued",
    )
    assert.deepEqual(window.errors(), [])
  },
)
