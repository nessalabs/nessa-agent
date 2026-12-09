import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openSettingsTab } from "../../src/window-settings.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const CLOUD_BOX = "[data-cloud-box]"
const SETTINGS = ".settings"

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

    await openSettingsTab(page, abort, "Connections", "Gateways")
    assert.equal(
      await page.locator(CLOUD_BOX).count(),
      0,
      "no Cloud Box row should exist before one is created",
    )
    assert.equal(
      await page.getByRole("button", { name: /Create Cloud Box/ }).count(),
      0,
      "Settings Gateways must not offer Create Cloud Box directly",
    )

    await page.keyboard.press("Escape")
    await waitFor(
      () => page.locator(SETTINGS).count(),
      (count) => count === 0,
      abort,
      "Settings to close before running project chat",
    )

    await createChatInWindow(
      page,
      client,
      agent,
      "Cloud box baseline prompt",
      "Cloud box baseline reply",
      abort,
    )

    await openSettingsTab(page, abort, "Connections", "Gateways")
    assert.equal(await page.locator(CLOUD_BOX).count(), 0)
    await page.keyboard.press("Escape")
    await waitFor(
      () => page.locator(SETTINGS).count(),
      (count) => count === 0,
      abort,
      "Settings to close after Gateways check",
    )

    assert.deepEqual(windowHandle.errors(), [])
  },
)
