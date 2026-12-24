import assert from "node:assert/strict"
import {
  advancedMode,
  closeSettings,
  gateway,
  openSettings,
  person,
  story,
} from "../../src/index.ts"

const page = ".settings-enterprise"

export default story(
  {
    rule: "ENTORG-015",
    scenario: "settings-window-of-one",
    needs: ["world.local", "world.window.chromium", "enterprise.status"],
    world: {
      gateway: gateway.local({ native: true }),
      people: { owner: person({ role: "owner" }) },
    },
  },
  async ({ people, abort }) => {
    const client = await people.owner.client()
    const status = await client.calls.organization.getEnterprise()
    assert.equal(status.ofOne, true, "a fresh gateway is alone in its enterprise of one")

    const window = await people.owner.window("chromium")
    try {
      await advancedMode(window.page, abort)
      await closeSettings(window.page, abort)
      await openSettings(window.page, abort, "Enterprise")
      const shown = window.page.locator(`${page} [data-enterprise="of-one"]`)
      await shown.waitFor({ timeout: 15_000 })
      assert.equal(
        await shown.locator("h2").textContent(),
        status.name,
        "the page names the enterprise the gateway answers",
      )
      assert.match(
        (await shown.textContent()) ?? "",
        /Just this organization/,
        "an organization alone says so",
      )
      assert.equal(
        await window.page.locator(`${page} [data-organization]`).count(),
        0,
        "an enterprise of one lists no organizations",
      )
      assert.equal(
        await window.page.locator(`${page} .teams-empty`).count(),
        0,
        "the read did not fail",
      )
      await closeSettings(window.page, abort)
    } finally {
      await window.close()
    }
  },
)
