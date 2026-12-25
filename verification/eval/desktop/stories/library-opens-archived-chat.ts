import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { openChat, runTurn } from "../artifacts.ts"
import { openLibrary, waitForCards } from "../pages/library.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

export default story(
  {
    rule: "LIBRARY-027",
    scenario: "opens-when-its-chat-is-archived",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.host",
      "agent.mock",
      "artifacts.list",
    ],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const chat = await openChat(owner)
    await runTurn(
      owner,
      world.agent("codex"),
      chat,
      "publish the plan",
      [writeFile("outputs/plan.md", "# The plan\n"), publish("outputs/plan.md")],
      "published",
      abort,
    )
    const opened = await people.owner.window("chromium", { host: "desktop" })
    const { page } = opened
    const view = page.locator("[data-artifact-view]").first()
    const openPlan = async (when: string) => {
      await openLibrary(page)
      await waitForCards(page, ["plan.md"], abort, `the archived chat's artifact ${when}`)
      await page.locator('[data-library-card="plan.md"] .library-card-open').click()
      await view
        .getByRole("heading", { name: "The plan", exact: true, level: 1 })
        .waitFor({ timeout: 15_000 })
      assert.equal(
        await view.getByRole("button", { name: /^(Show|Hide) chat$/ }).count(),
        0,
        `no chat beside it ${when}`,
      )
      await view.locator('[data-artifact-action="comments"]').click()
      await view.getByRole("textbox", { name: "Comment" }).waitFor()
      assert.equal(
        await view.getByRole("button", { name: "Ask agent" }).count(),
        0,
        `nothing offers to ask an agent that cannot be reached ${when}`,
      )
      await view.getByRole("button", { name: "More" }).click()
      await page.getByRole("menuitemradio", { name: "Wide" }).waitFor()
      assert.equal(
        await page.getByRole("menuitem", { name: "Show in Outputs" }).count(),
        0,
        `nor to show outputs the window does not hold ${when}`,
      )
      assert.equal(await page.locator('[data-output-action="refresh"]').count(), 0)
      await page.keyboard.press("Escape")
      await view.getByRole("button", { name: "Close", exact: true }).last().click()
      await view.waitFor({ state: "detached" })
    }

    const row = page.locator(`[data-session-row="${chat}"]`).first()
    await row.waitFor()
    await owner.sessions.archive({ sessionId: chat })
    await row.waitFor({ state: "detached" })
    await openPlan("while the window runs")

    await page.reload()
    await openPlan("after the window opens again")
    assert.deepEqual(opened.errors(), [])
  },
)
