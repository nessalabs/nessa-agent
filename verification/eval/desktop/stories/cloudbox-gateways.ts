import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { closeSettings, openSettings } from "../../src/window-settings.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const CLOUD_BOX = "[data-cloud-box]"

async function devicesDrawn(page: Page, abort: AbortSignal): Promise<void> {
  await openSettings(page, abort, "Devices")
  await waitFor(
    () => page.locator('[data-devices-page="list"] [data-devices-hub]').count(),
    (count) => count === 1,
    abort,
    "Settings › Devices to be drawn",
  )
}

export default story(
  {
    rule: "CLOUDBOX-001",
    scenario: "cloudbox-gateways-clean-before-creation",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const windowHandle = await people.owner.window("chromium", { host: "desktop" })
    const { page } = windowHandle

    await devicesDrawn(page, abort)
    assert.equal(
      await page.locator(CLOUD_BOX).count(),
      0,
      "no Cloud Box row should exist before one is created",
    )
    assert.equal(
      await page.getByRole("button", { name: /Create Cloud Box/ }).count(),
      0,
      "Settings › Devices must not offer Create Cloud Box directly",
    )

    await closeSettings(page, abort)

    await createChatInWindow(
      page,
      client,
      agent,
      "Cloud box baseline prompt",
      "Cloud box baseline reply",
      abort,
    )

    await devicesDrawn(page, abort)
    assert.equal(await page.locator(CLOUD_BOX).count(), 0)
    await closeSettings(page, abort)

    assert.deepEqual(windowHandle.errors(), [])
  },
)
