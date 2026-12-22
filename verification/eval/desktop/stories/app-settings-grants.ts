import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { installPackage } from "../apps.ts"
import {
  grantSwitches,
  hostWindow,
  openAppPage,
  settledApps,
  switchedOn,
  uninstallApp,
} from "../pages/apps.ts"

export default story(
  {
    rule: "APPGRANT-003",
    scenario: "settings-switches-follow-asks",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const owner = await people.owner.client()
    const appId = `asks-${randomUUID().slice(0, 8)}`
    await installPackage(owner, appId, (manifest) => ({
      ...manifest,
      desktop: ["notifications", "tray"],
    }))
    const { window, host } = await hostWindow(people.owner, abort)
    const page = window.page
    await openAppPage(page, abort, appId)
    await page.locator(`[data-installed-app-open="${appId}"]`).click()
    const switches = grantSwitches(page, appId)
    await switches.nth(1).waitFor()
    assert.equal(await switches.count(), 2, "one switch per ask")
    assert.deepEqual(
      [await switchedOn(switches.nth(0)), await switchedOn(switches.nth(1))],
      [false, false],
      "installed from elsewhere, neither is granted",
    )
    assert.deepEqual(await host.appGrants(appId), {
      requested: ["notifications", "tray"],
      granted: [],
    })
    assert.ok(
      !(await host.asked()).appConfirms.some((each) => each.appId === appId),
      "Open asks no dialog",
    )

    await switches.nth(0).click()
    await waitFor(
      () => switchedOn(switches.nth(0)),
      (on) => on,
      abort,
      "notifications to show on",
    )
    await switches.nth(0).click()
    await waitFor(
      () => switchedOn(switches.nth(0)),
      (on) => !on,
      abort,
      "notifications to show off",
    )
    assert.deepEqual(
      (await host.asked()).appGrantChanges
        .filter((each) => each.appId === appId)
        .map((each) => [each.request, each.on]),
      [
        ["notifications", true],
        ["notifications", false],
      ],
    )

    await page.locator(`[data-installed-app-stop="${appId}"]`).click()
    await page.locator(`[data-installed-app-open="${appId}"]`).waitFor()
    await settledApps(page, abort, "Stop")
    await uninstallApp(page, abort, appId)
    await waitFor(
      () => host.asked(),
      (asked) => asked.appRemoved.includes(appId),
      abort,
      "the uninstalled app's launcher to be removed",
    )
    assert.deepEqual(await host.appGrants(appId), { requested: [], granted: [] })
    assert.deepEqual(window.errors(), [])
  },
)
