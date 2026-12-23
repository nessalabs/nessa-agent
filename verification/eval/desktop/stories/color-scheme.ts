import assert from "node:assert/strict"
import { gateway, story, waitFor } from "../../src/index.ts"

export default story(
  {
    rule: "SCHEME-002",
    scenario: "choose-light-and-reopen",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  async ({ people, abort }) => {
    const window = await people.owner.window("chromium")
    const { page } = window
    const look = () =>
      page.evaluate(() => ({
        dark: document.documentElement.classList.contains("dark"),
        page: getComputedStyle(document.body).backgroundColor,
      }))
    const settle = (dark: boolean, name: string) =>
      waitFor(look, (now) => now.dark === dark, abort, name)

    const before = await settle(true, "the window to start dark")
    await page.keyboard.press("ControlOrMeta+Comma")
    await page
      .locator(".settings-nav-item:not(.settings-result)", { hasText: "Appearance" })
      .click()
    await page
      .locator('[data-setting="color-scheme"]')
      .locator('[data-value="light"]')
      .click({ timeout: 15_000 })
    const light = await settle(false, "the window to turn light")
    assert.notEqual(light.page, before.page)

    await page.reload()
    await settle(false, "the window to reopen light")
    assert.deepEqual(window.errors(), [])
  },
)
