import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, story } from "../../src/index.ts"
import { APPS_AUDIT, auditRecords } from "../records/audit.ts"
import { createApp, hostWindow } from "../pages/apps.ts"
import { settingsPanel } from "../../src/window-settings.ts"

export default story(
  {
    rule: "INSTAPP-001",
    scenario: "cancel-keeps-nothing",
    needs: ["world.local", "world.window.chromium", "world.window.host", "records.read"],
    world: { gateway: gateway.local(), records: [auditRecords] },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.client()
    const { window, host } = await hostWindow(people.owner, abort)
    const appId = `cancelled-${randomUUID().slice(0, 8)}`
    const digest = await createApp(window.page, host, appId, false, abort)
    assert.match(digest, /^[0-9a-f]{64}$/, "the dialog names the package's digest")
    await window.page.locator("[data-create-app]:enabled").waitFor()
    assert.equal(
      await window.page.locator(`${settingsPanel} [data-create-app]`).count(),
      1,
      "the Apps tab is inside the Settings panel the iframe count looks in",
    )
    assert.equal(
      await window.page.locator(`${settingsPanel} iframe`).count(),
      0,
      "Settings draws no app",
    )
    assert.deepEqual(
      (await owner.apps.installed()).map((app) => app.appId),
      [],
      "Cancel installs nothing",
    )
    assert.equal(
      (await world.records.read(APPS_AUDIT)).length,
      0,
      "Cancel records nothing",
    )
    assert.deepEqual((await host.asked()).appPlaced, [], "Cancel places no launcher")
    assert.deepEqual(window.errors(), [])
  },
)
