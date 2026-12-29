import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { openLibraryPlace } from "../pages/library-tabs.ts"
import { sampleIssuesWindow } from "../sample-window.ts"

export default story(
  {
    rule: "LIBTAB-014",
    scenario: "library-draws-one-add",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async (context) => {
    const page = await sampleIssuesWindow("chromium", context)
    const add = page.locator(".issues-add:visible")
    const home = page.locator(".library-home:not([hidden])")
    const own = home.locator("[data-library-add]")
    await openLibraryPlace(page)
    await own.waitFor()
    assert.equal(await add.count(), 0, "Add on the Library page")
    assert.equal((await own.innerText()).trim(), "New")
    for (const width of [1440, 760, 480, 400]) {
      await page.setViewportSize({ width, height: 800 })
      const [head, box, title] = await Promise.all(
        [home.locator(".library-head"), own, home.locator(".library-title")].map((each) =>
          each.boundingBox(),
        ),
      )
      assert.ok(head && box && title, `${width} wide: the row is drawn`)
      const right = head.x + head.width
      assert.ok(
        Math.abs(box.x + box.width - right) <= 1,
        `${width} wide: New ends the row`,
      )
      assert.ok(box.x >= title.x + title.width, `${width} wide: New is over the title`)
      assert.ok(
        Math.abs(box.y + box.height / 2 - title.y - title.height / 2) <= 1,
        `${width} wide: New stands beside the title`,
      )
    }
    await page.setViewportSize({ width: 1440, height: 800 })

    await home.locator("[data-library-card] .library-card-open").first().click()
    await page.locator(".artifact-tab:visible").waitFor()
    await add.waitFor()
    assert.equal(await add.count(), 1, "one Add beside an artifact")

    await page.locator('.project-tabs [role="tab"]').first().click()
    await own.waitFor()
    await add.waitFor({ state: "hidden" })

    await page.keyboard.press("ControlOrMeta+t")
    await page.locator(".library-new-tab:visible").waitFor()
    await add.waitFor()
  },
)
