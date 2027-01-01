import assert from "node:assert/strict"
import { advancedMode, gateway, mock, story, waitFor } from "../../src/index.ts"
import { closeSettings, openSettings } from "../../src/window-settings.ts"
import { runTurn } from "../artifacts.ts"
import { projectChatInWindow } from "../linked-pages.ts"

const start = {
  do: "tool",
  title: "Start the shop",
  call: {
    server: "nessa-services",
    tool: "start",
    arguments: { name: "Shop", command: "exec sleep 600" },
  },
}

export default story(
  {
    rule: "PROJTOOLS-009",
    scenario: "off-for-an-agent",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const codex = world.agent("codex")
    const { page, errors } = await people.owner.window("chromium")
    await page.setViewportSize({ width: 1280, height: 860 })
    await advancedMode(page, abort)
    await projectChatInWindow(page, owner, codex, "In the app.", abort)
    const sessionId = (await owner.sessions.list({})).items[0]!.sessionId

    const pick = async (way: string) => {
      await openSettings(page, abort, "Tools")
      await page.locator('[data-tool="services"] [data-choice-trigger]').click()
      await page.getByRole("menuitemradio", { name: way, exact: true }).click()
      await waitFor(
        () => owner.projects.getProjectTool({}),
        ({ effective }) => effective.services === (way === "Off" ? "off" : "always"),
        abort,
        `Services to be ${way}`,
      )
      await closeSettings(page, abort)
    }
    await pick("Always")
    const button = page.locator('[data-companion="/services"]').first()
    await button.waitFor()
    await pick("Off")
    await button.waitFor({ state: "detached" })

    await runTurn(owner, codex, sessionId, "Run it.", [start], "No.", abort)
    const told = JSON.stringify(await owner.sessions.get({ sessionId }))
    assert.match(told, /The person turned Services off here/)
    assert.equal(await button.count(), 0)
    assert.deepEqual(errors(), [])
  },
)
