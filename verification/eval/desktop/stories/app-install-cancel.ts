import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, story } from "../../src/index.ts"
import { APPS_AUDIT, auditRecords, type AuditRecord } from "../records/audit.ts"
import { addApp, hostWindow, offerApp } from "../pages/apps.ts"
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
    const appId = `cancelled-${randomUUID().slice(0, 8)}`
    const offered = await offerApp(owner, appId)
    const { window, host } = await hostWindow(people.owner, abort)
    const digest = await addApp(window.page, host, appId, offered, false, abort)
    assert.equal(digest, offered, "the sheet names the offered package's digest")
    assert.equal(
      await window.page.locator(`${settingsPanel} [data-plugins]`).count(),
      1,
      "the Plugins page is inside the Settings panel the iframe count looks in",
    )
    assert.equal(
      await window.page.locator(`${settingsPanel} iframe`).count(),
      0,
      "Settings draws no app",
    )
    assert.deepEqual(
      (await owner.calls.plugins.list()).apps.map((app) => app.appId),
      [],
      "Cancel installs nothing",
    )
    assert.equal(
      (await world.records.read<AuditRecord>(APPS_AUDIT)).filter(
        ({ value }) => value.kind === "app_install",
      ).length,
      0,
      "Cancel records no install",
    )
    assert.deepEqual((await host.asked()).appPlaced, [], "Cancel places no launcher")
    assert.deepEqual(window.errors(), [])
  },
)
