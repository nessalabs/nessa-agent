import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { createApp, hostWindow } from "../pages/apps.ts"

const CREATE_APP_KIND = '[data-setting="create-app"] [data-create-app-kind]'

export default story(
  {
    rule: "DYNAPP-001",
    scenario: "dynamic-node-app-install-and-uninstall",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const client = await people.owner.app()
    const { window: windowHandle, host } = await hostWindow(people.owner, abort)
    const { page } = windowHandle
    const appId = "eval-dynamic-node-app"

    try {
      const kindControl = page.locator(CREATE_APP_KIND)
      await waitFor(
        () => kindControl.count(),
        (count) => count >= 1,
        abort,
        "create-app runtime selector to render",
      )
      const select = kindControl.locator("select").first()
      if ((await select.count()) > 0) {
        await select.selectOption("node")
      } else {
        await kindControl.first().click()
        const option = page.getByRole("menuitemradio", { name: /node/i }).first()
        await waitFor(
          () => option.count(),
          (count) => count === 1,
          abort,
          "Node runtime menuitemradio option to open",
        )
        await option.click()
      }

      const digest = await createApp(page, host, appId, true, abort)
      assert.ok(
        digest.length > 0,
        "host install confirmation must include package digest",
      )

      const read = await client.apps.read(appId)
      assert.equal(read.review.server?.runtime, "node")
      assert.equal(read.review.server?.entry, "server/main.mjs")

      await client.apps.uninstall(appId, randomUUID())
      const remaining = await client.apps.installed()
      assert.equal(
        remaining.some((item) => item.appId === appId),
        false,
        "uninstalled dynamic Node app must be removed from apps.installed",
      )
    } finally {
      await client.apps.uninstall(appId, randomUUID()).catch(() => undefined)
    }

    assert.deepEqual(windowHandle.errors(), [])
  },
)
