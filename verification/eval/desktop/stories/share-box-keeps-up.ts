import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"

const FOLLOWS = "Show changes as you make them"

export default story(
  {
    rule: "PAGEUI-014",
    scenario: "edited-note-asks-for-no-update-until-following-is-off",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people }) => {
    const base = await people.owner.window("chromium", { host: "desktop" })
    const page = await base.page.context().newPage()
    const errors: string[] = []
    page.on("pageerror", (error) => errors.push(error.message))
    try {
      await page.setViewportSize({ width: 1280, height: 860 })
      await page.goto(new URL("/desktop.html?cloud=doc-edited", base.page.url()).href)
      await page.getByRole("button", { name: "Lisbon notes" }).first().click()
      const action = page.locator("[data-artifact-action='publish']")
      await action.waitFor()
      assert.equal(await action.getAttribute("aria-label"), "Share")
      await action.click()

      const box = page.locator(".publish-dialog")
      const follows = box.getByRole("switch", { name: FOLLOWS })
      await follows.waitFor()
      assert.equal(await follows.getAttribute("aria-checked"), "true")
      assert.doesNotMatch(await box.innerText(), /is ready|still see/)
      for (const size of [
        { width: 800, height: 480 },
        { width: 1280, height: 860 },
      ]) {
        await page.setViewportSize(size)
        const spot = await follows.boundingBox()
        assert(spot)
        const [x, y] = [spot.x + spot.width / 2, spot.y + spot.height / 2]
        await page.mouse.click(x, y)
        await box.getByText("Version 2 is ready").waitFor()
        const under = await page.evaluate(
          ([left, top]) =>
            document.elementFromPoint(left!, top!)?.closest("button")?.textContent ?? "",
          [x, y],
        )
        assert.doesNotMatch(under, /Update/)
        await page.mouse.click(x, y)
        await box.getByText("Version 2 is ready").waitFor({ state: "detached" })
      }
      await follows.click()
      await box.getByText("Version 2 is ready").waitFor()
      await box.getByText("People still see version 1.").waitFor()
      await box.getByText("Only people you add open it.").waitFor()
      await follows.click()
      await box.getByText("Version 2 is ready").waitFor({ state: "detached" })
      await box.getByText("Only people you add open it.").waitFor()
      assert.deepEqual(errors, [])
    } finally {
      await page.close()
    }
    assert.deepEqual(base.errors(), [])
  },
)
