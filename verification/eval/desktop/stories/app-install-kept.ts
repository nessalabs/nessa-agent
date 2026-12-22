import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { auditRecords } from "../records/audit.ts"
import { audited } from "../apps.ts"
import { createApp, hostWindow } from "../pages/apps.ts"
import { settingsPanel } from "../../src/window-settings.ts"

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
    const { window, host } = await hostWindow(people.owner, abort)
    const appId = `kept-${randomUUID().slice(0, 8)}`
    const cancelled = await createApp(window.page, host, appId, false, abort)
    const digest = await createApp(window.page, host, appId, true, abort)
    assert.equal(digest, cancelled, "the sheet names the same package after a Cancel")
    await window.page.locator(`[data-installed-app="${appId}"]`).waitFor()
    assert.equal(
      await window.page.locator(`${settingsPanel} [data-create-app]`).count(),
      1,
      "the Apps tab is inside the Settings panel the iframe count looks in",
    )
    assert.equal(
      await window.page.locator(`${settingsPanel} iframe`).count(),
      0,
      "Settings draws no app it installs",
    )
    assert.equal((await owner.apps.read(appId)).review.digest, digest)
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
