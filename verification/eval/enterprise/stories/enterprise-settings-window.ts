import assert from "node:assert/strict"
import {
  advancedMode,
  closeSettings,
  gateway,
  openSettings,
  person,
  story,
} from "../../src/index.ts"

export default story(
  {
    rule: "ENTORG-015",
    scenario: "settings-window-of-one",
    needs: ["world.local", "world.window.chromium", "enterprise.get"],
    world: {
      gateway: gateway.local({ native: true }),
      people: { owner: person({ role: "owner" }) },
    },
  },
  async ({ people, abort }) => {
    const client = await people.owner.client()
    const status = await client.organization.getEnterprise()
    assert.equal(status.ofOne, true, "a fresh gateway is alone in its enterprise of one")

    const window = await people.owner.window("chromium")
    try {
      await advancedMode(window.page, abort)
      await closeSettings(window.page, abort)
      await openSettings(window.page, abort, "People")
      await window.page.locator("[data-people-alone]").waitFor({ timeout: 15_000 })
      assert.deepEqual(
        await window.page.locator(".settings-scope").allTextContents(),
        ["General", "Agents"],
        "someone alone has no organization tab",
      )
      await window.page.getByLabel("Search settings").fill("enterprise")
      await window.page.locator(".settings-nav-empty").waitFor({ timeout: 15_000 })
      await closeSettings(window.page, abort)
    } finally {
      await window.close()
    }
  },
)
