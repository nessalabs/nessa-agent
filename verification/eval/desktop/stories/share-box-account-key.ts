import assert from "node:assert/strict"
import { gateway, story, waitFor } from "../../src/index.ts"
import { pressInBox, shareBox } from "../pages/share-box.ts"

export default story(
  {
    rule: "PAGEUI-010",
    scenario: "private-asks-for-the-key-in-the-window",
    needs: ["world.local", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local() },
  },
  async ({ people, abort }) => {
    const base = await people.owner.window("chromium", { host: "desktop" })
    const page = await base.page.context().newPage()
    const errors: string[] = []
    page.on("pageerror", (error) => errors.push(error.message))
    const step = page.locator("[data-account-key-opening]")
    const gone = () =>
      waitFor(
        () => step.count(),
        (count) => count === 0,
        abort,
        "the account key step to close",
      )
    try {
      await page.setViewportSize({ width: 1280, height: 860 })
      await page.goto(
        new URL("/desktop.html?cloud=publish-new-computer", base.page.url()).href,
      )
      await page.getByText("Publish the trip planner").first().click()
      await page.getByRole("button", { name: "Change…", exact: true }).first().click()
      await shareBox(page).getByRole("button", { name: "Who can open it" }).click()
      await page.getByRole("menuitemradio", { name: "Only people you add" }).click()
      await pressInBox(page, "Publish")
      await step.waitFor()
      await waitFor(
        () => shareBox(page).evaluate((each) => getComputedStyle(each).pointerEvents),
        (pressable) => pressable === "none",
        abort,
        "the step to be the dialog on top",
      )
      await page.keyboard.press("Escape")
      await gone()
      assert.equal(await page.getByText("Version 3 is live.").count(), 0)
      assert.equal(await shareBox(page).count(), 1, "the Share box stays open")
      await waitFor(
        () =>
          shareBox(page)
            .getByRole("button", { name: "Publish", exact: true })
            .evaluate((each) => each === document.activeElement),
        (back) => back,
        abort,
        "the keyboard back on Publish",
      )
      await pressInBox(page, "Publish")
      await page.getByRole("button", { name: "Ask my devices" }).click()
      await page.getByRole("button", { name: "Yes, it’s the same" }).click()
      await gone()
      await page.getByText("Version 3 is live.").first().waitFor()
      const links = await page.locator(".publish-link-address").allTextContents()
      assert.match(links.join(), /^nessa\.page\/p\/[^#]+#trip-planner$/)
      assert.deepEqual(errors, [])
    } finally {
      await page.close()
    }
    assert.deepEqual(base.errors(), [])
  },
)
