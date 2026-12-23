import assert from "node:assert/strict"
import { advancedMode, gateway, person, story } from "../../src/index.ts"
import { openUsage, usage } from "../usage-window.ts"

export default story(
  {
    rule: "EVALWORLD-020",
    scenario: "non-owner-admin-window",
    needs: ["world.hosted", "people.window", "world.window.chromium"],
    world: {
      gateway: gateway.hosted(),
      people: {
        owner: person({ role: "owner" }),
        ada: person({ role: "admin" }),
      },
    },
  },
  async ({ people, abort }) => {
    const app = await people.ada.app()
    const session = await app.calls.connection.get()
    assert.equal(session.principalId, people.ada.principalId)

    const window = await people.ada.window("chromium")
    try {
      assert.deepEqual(
        window.errors(),
        [],
        "signing in a non-owner window leaves no page error",
      )
      await advancedMode(window.page, abort)
      await openUsage(window.page, abort)
      await window.page.locator(usage.cap).waitFor({ timeout: 15_000 })
    } finally {
      await window.close()
    }
  },
)
