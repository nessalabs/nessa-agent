import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"

const LOOK_MS = 3_000

export default story(
  {
    rule: "ACCOUNTKEY-017",
    scenario: "parts-that-do-not-load",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const { page } = await people.owner.window("chromium", { host: "desktop" })
    const html = await (await page.request.get(page.url())).text()
    let refused = 0
    await page.route("**/assets/*.js", (route) => {
      const file = new URL(route.request().url()).pathname
      if (html.includes(file.slice(file.lastIndexOf("/")))) return route.continue()
      refused += 1
      return route.abort("connectionrefused")
    })
    await page.reload({ waitUntil: "domcontentloaded" })
    await waitFor(
      () => refused,
      (count) => count > 0,
      abort,
      "a part of the window to be kept from loading",
    )
    await page.waitForTimeout(LOOK_MS)
    assert.equal(
      await page.locator('[data-surface-place="overlay"]').count(),
      0,
      "nothing covers a window in which nobody opened anything",
    )
    await page.getByText("Library", { exact: true }).first().click({ trial: true })
  },
)
