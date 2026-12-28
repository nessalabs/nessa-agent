import assert from "node:assert/strict"
import { gateway, story, waitFor } from "../../src/index.ts"
import { report, withSetupWindow } from "../setup-window.ts"

export default story(
  {
    rule: "ONBOARD-002",
    scenario: "agents-offered-while-starting",
    needs: ["world.local", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local() },
  },
  async ({ people, abort }) => {
    const base = await people.owner.window("chromium", { host: "desktop" })
    await withSetupWindow(
      base,
      { revision: 1, state: "starting", step: "preparing" },
      { claude: "ready", codex: "needs-authentication" },
      async (page) => {
        const button = (name: string) => page.getByRole("button", { name, exact: true })
        await button("Get started").click()
        await button("Codex").click()
        assert.equal(await button("Claude").getAttribute("aria-disabled"), null)
        assert.equal(await page.getByRole("progressbar").count(), 0)
        await button("Continue").click()
        await waitFor(
          () => button("Codex").count(),
          (count) => count === 0,
          abort,
          "the shortcut step to replace the picker",
        )

        await report(page, { revision: 2, state: "ready" })
        const signIn = button("Codex, needs sign-in")
        await waitFor(
          () => signIn.count(),
          (count) => count === 1,
          abort,
          "the picker to return with what Codex needs",
        )
        assert.equal(await signIn.getAttribute("aria-pressed"), "false")
        assert.equal(await button("Continue").isDisabled(), true)
        await button("Claude").click()
        assert.equal(await button("Continue").isEnabled(), true)
      },
    )
    assert.deepEqual(base.errors(), [])
  },
)
