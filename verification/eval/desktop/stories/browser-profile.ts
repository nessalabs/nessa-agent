import assert from "node:assert/strict"
import { gateway, mock, openSettings, story, waitFor } from "../../src/index.ts"

export default story(
  {
    rule: "BPROFILE-005",
    scenario: "browser-profile-search-and-sign-out",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const window = await people.owner.window("chromium", { host: "desktop" })
    const { page } = window
    await openSettings(page, abort, "Browser")
    const panel = page.locator("#settings-panel")
    await waitFor(
      () => panel.locator('[aria-label="Search with: Google"]').count(),
      (count) => count === 1,
      abort,
      "Search with Google",
    )
    const text = await panel.innerText()
    assert.match(text, /Sign-ins/)
    assert.match(text, /Sign out of all/)
    assert.doesNotMatch(text, /Allowed sites|Proxy|Certificates|Browser access/)
    await panel.locator('[aria-label="Search with: Google"]').click()
    await page.locator('[data-value="duckduckgo"]').click()
    await waitFor(
      () => panel.locator('[aria-label="Search with: DuckDuckGo"]').count(),
      (count) => count === 1,
      abort,
      "Search with DuckDuckGo",
    )
  },
)
