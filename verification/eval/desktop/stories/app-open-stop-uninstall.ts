import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { auditRecords } from "../records/audit.ts"
import { audited } from "../apps.ts"
import {
  addApp,
  appCard,
  hostWindow,
  offerApp,
  openAppPage,
  openAppsSettings,
  settledApps,
  uninstallApp,
} from "../pages/apps.ts"
import { closeSettings } from "../../src/window-settings.ts"

export default story(
  {
    rule: "INSTAPP-002",
    scenario: "open-stop-uninstall-one",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.host",
      "agent.mock",
      "records.read",
    ],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex() },
      records: [auditRecords],
    },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.client()
    const suffix = randomUUID().slice(0, 8)
    const appId = `running-${suffix}`
    const kept = `kept-${suffix}`
    const offered = await offerApp(owner, appId)
    const keptOffered = await offerApp(owner, kept)
    const { window, host } = await hostWindow(people.owner, abort)
    const page = window.page
    const digest = await addApp(page, host, appId, offered, true, abort)
    await addApp(page, host, kept, keptOffered, true, abort)
    await openAppPage(page, abort, appId)

    await page.locator(`[data-installed-app-open="${appId}"]`).click()
    const opened = await waitFor(
      () => host.asked(),
      (asked) => asked.appOpens.some((each) => each.appId === appId),
      abort,
      "the host to be asked to open the app",
    )
    assert.deepEqual(
      opened.appOpens.filter((each) => each.appId === appId),
      [{ appId, digest }],
      "Open hands the host the package the gateway kept",
    )
    await page
      .locator(`[data-installed-app-running][data-installed-app="${appId}"]`)
      .waitFor()

    await page.locator(`[data-installed-app-stop="${appId}"]`).click()
    await page.locator(`[data-installed-app-open="${appId}"]`).waitFor()

    await settledApps(page, abort, "Stop")
    await uninstallApp(page, abort, appId)
    assert.deepEqual(
      (await owner.calls.plugins.list()).apps.map((app) => app.appId),
      [kept],
      "Uninstall removes that app only",
    )
    const removed = await waitFor(
      () => host.asked(),
      (asked) => asked.appRemoved.includes(appId),
      abort,
      "the uninstalled app's launcher to be removed",
    )
    assert.ok(!removed.appRemoved.includes(kept), "the other app keeps its launcher")
    assert.ok(
      await audited(world, appId, "app_uninstall", "uninstalled"),
      "the apps audit records the uninstall",
    )

    await closeSettings(page, abort)
    await owner.calls.plugins.uninstall({ appId: kept }, { requestId: randomUUID() })
    await openAppsSettings(page, abort)
    await page.locator(appCard(kept)).waitFor({ state: "detached" })
    await waitFor(
      () => host.asked(),
      (asked) => asked.appRemoved.includes(kept),
      abort,
      "the launcher of the app uninstalled elsewhere to be removed",
    )
    assert.deepEqual(window.errors(), [])
  },
)
