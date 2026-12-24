import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"
import { addApp, hostWindow, offerApp } from "../pages/apps.ts"
import { openedPackage } from "../../src/client-steps.ts"

export default story(
  {
    rule: "DYNAPP-001",
    scenario: "dynamic-node-app-install-and-uninstall",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const client = await people.owner.app()
    const appId = "eval-dynamic-node-app"
    const offered = await offerApp(client, appId, "node")
    const { window: windowHandle, host } = await hostWindow(people.owner, abort)
    const { page } = windowHandle

    try {
      const digest = await addApp(page, host, appId, offered, true, abort)
      assert.equal(digest, offered, "the host is told the offered package's digest")

      const read = await openedPackage(client, client.calls.plugins.getPackage({ appId }))
      assert.equal(read.review.server?.runtime, "node")
      assert.equal(read.review.server?.entry, "server/main.mjs")

      await client.calls.plugins.uninstall({ appId }, { requestId: randomUUID() })
      const remaining = (await client.calls.plugins.list()).apps
      assert.equal(
        remaining.some((item) => item.appId === appId),
        false,
        "uninstalled dynamic Node app must be removed from apps.installed",
      )
    } finally {
      await client.calls.plugins
        .uninstall({ appId }, { requestId: randomUUID() })
        .catch(() => undefined)
    }

    assert.deepEqual(windowHandle.errors(), [])
  },
)
