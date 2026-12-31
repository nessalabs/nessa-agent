import assert from "node:assert/strict"
import { advancedMode, gateway, mock, story, waitFor } from "../../src/index.ts"
import { closeSettings } from "../../src/window-settings.ts"
import { makeChannel } from "../../turns/pages/channels.ts"
import { everyProject } from "../../src/client-steps.ts"

const NAME = "Branches Eval"

export default story(
  {
    rule: "THREADBRANCH-006",
    scenario: "in-the-window",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const client = await people.owner.app()
    const window = await people.owner.window("chromium")
    const { page } = window
    const made = await makeChannel(page, client, { name: NAME }, abort)
    assert.equal(made.ownBranches, true)
    const opens = async () => {
      const inSidebar = page
        .locator(".workspace-sidebar nav")
        .getByText(NAME, { exact: true })
        .first()
      await inSidebar.waitFor()
      await inSidebar.hover()
      await page.locator(`[data-channel-settings-open="${made.projectId}"]`).click()
      const sheet = page.locator("[data-channel-settings]")
      await sheet.waitFor()
      return sheet.locator(`[data-thread-branches="${made.projectId}"]`)
    }
    const hidden = await opens()
    assert.equal(await hidden.count(), 0)
    await page.keyboard.press("Escape")

    await advancedMode(page, abort)
    await closeSettings(page, abort)
    const row = await opens()
    const control = row.getByRole("switch", { name: "New branch for each task" })
    assert.equal(await control.getAttribute("aria-checked"), "true")
    await control.click()
    await waitFor(
      async () => {
        const { channels } = await everyProject(client)
        return channels.find((each) => each.projectId === made.projectId)
      },
      (kept) => kept?.ownBranches === false,
      abort,
      "the gateway to keep the choice",
    )
    await waitFor(
      () => control.getAttribute("aria-checked"),
      (checked) => checked === "false",
      abort,
      "the switch to show it",
    )
    assert.equal(await row.getByRole("alert").count(), 0)
    assert.deepEqual(window.errors(), [])
  },
)
