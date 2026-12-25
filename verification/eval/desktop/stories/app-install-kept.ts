import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { auditRecords } from "../records/audit.ts"
import { audited } from "../apps.ts"
import { addApp, appCard, hostWindow, offerApp } from "../pages/apps.ts"
import { settingsPanel } from "../../src/window-settings.ts"
import { openedPackage } from "../../src/client-steps.ts"

export default story(
  {
    rule: "INSTAPP-001",
    scenario: "install-keeps-reviewed-package",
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
    const appId = `kept-${randomUUID().slice(0, 8)}`
    const offered = await offerApp(owner, appId)
    const { window, host } = await hostWindow(people.owner, abort)
    const cancelled = await addApp(window.page, host, appId, offered, false, abort)
    const digest = await addApp(window.page, host, appId, offered, true, abort)
    assert.equal(digest, cancelled, "the sheet names the same package after a Cancel")
    await window.page.locator(appCard(appId)).waitFor()
    assert.equal(
      await window.page.locator(`${settingsPanel} [data-plugins]`).count(),
      1,
      "the Plugins page is inside the Settings panel the iframe count looks in",
    )
    assert.equal(
      await window.page.locator(`${settingsPanel} iframe`).count(),
      0,
      "Settings draws no app it installs",
    )
    assert.equal(
      (await openedPackage(owner, owner.plugins.getPackage({ pluginId: appId }))).review
        .digest,
      digest,
    )
    for (const phase of ["requested", "installed"])
      assert.ok(
        await audited(world, appId, "app_install", phase),
        `the apps audit records the install as ${phase}`,
      )
    const placed = await waitFor(
      () => host.asked(),
      (asked) => asked.appPlaced.some((each) => each.appId === appId),
      abort,
      "the host to place the installed app's launcher",
    )
    assert.deepEqual(
      placed.appPlaced.filter((each) => each.appId === appId),
      [{ appId, digest }],
    )
    assert.deepEqual(window.errors(), [])
  },
)
