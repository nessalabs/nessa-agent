import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"

export default story(
  {
    rule: "PAGEUI-009",
    scenario: "agent-asks-then-the-person-publishes-privately-opens-it-up-and-deletes",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const base = await people.owner.window("chromium", { host: "desktop" })
    const page = await base.page.context().newPage()
    const errors: string[] = []
    page.on("pageerror", (error) => errors.push(error.message))
    const shows = (words: string) =>
      waitFor(
        () => page.getByText(words, { exact: true }).first().isVisible(),
        (visible) => visible,
        abort,
        `"${words}" to show`,
      )
    const press = (name: string) =>
      page.getByRole("button", { name, exact: true }).first().click()
    const openTo = async (label: string, who: string) => {
      await page.getByRole("button", { name: label }).click()
      await page.getByRole("menuitemradio", { name: who }).click()
    }
    const links = () => page.locator(".publish-link-address").allTextContents()

    try {
      await page.setViewportSize({ width: 1280, height: 860 })
      await page.goto(new URL("/desktop.html?cloud=publish-agent", base.page.url()).href)
      await page.getByText("Publish the trip planner").first().click()
      await shows("Publish Trip planner?")
      await press("Change…")
      await shows("Publish Trip planner")
      assert.equal(
        await page.locator("[data-publish-ask]").count(),
        0,
        "asking for a change refuses the agent's request",
      )
      await openTo("Who can open it", "Only people you add")
      await press("Publish")
      await shows("Version 3 is live.")
      assert.match((await links()).join(), /^nessa\.page\/p\/[^#]+#trip-planner$/)

      await openTo("Who can open it", "Anyone with the link")
      await shows("Make Trip planner public?")
      await press("Make public")
      await shows("Version 3 is live.")
      assert.deepEqual(await links(), ["trip-planner-sam.nessa.page"])

      await press("All settings")
      await page.locator("[data-page-settings]").waitFor()
      await press("Delete…")
      await shows("Delete Trip planner?")
      await press("Delete")
      await waitFor(
        () => page.locator("[data-page-settings]").count(),
        (count) => count === 0,
        abort,
        "the Library to show again",
      )
      assert.equal(await page.getByRole("dialog").count(), 0)
      assert.equal(
        await page.evaluate(() => getComputedStyle(document.body).pointerEvents),
        "auto",
        "the window takes presses again",
      )
      assert.deepEqual(errors, [])
    } finally {
      await page.close()
    }
    assert.deepEqual(base.errors(), [])
  },
)
