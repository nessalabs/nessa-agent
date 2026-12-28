import assert from "node:assert/strict"
import { gateway, story, waitFor } from "../../src/index.ts"
import { report, withSetupWindow } from "../setup-window.ts"

export default story(
  {
    rule: "ONBOARD-003",
    scenario: "cannot-start-shows-art-and-try-again",
    needs: ["world.local", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local() },
  },
  async ({ people, abort }) => {
    const base = await people.owner.window("chromium", { host: "desktop" })
    await withSetupWindow(
      base,
      { revision: 1, state: "failed", message: "the reason stays out of sight" },
      { claude: "ready" },
      async (page) => {
        const heading = page.getByRole("heading", { name: "Nessa can’t start" })
        const pane = page.locator(".nessa-setup-pane")
        const art = page.locator('.nessa-setup-art [data-slot="failure-art"]')
        await page.getByRole("button", { name: "Get started", exact: true }).click()
        await heading.waitFor()
        await waitFor(
          () => pane.locator("svg").count(),
          (count) => count === 0,
          abort,
          "the step to hold no icon",
        )
        assert.equal((await pane.innerText()).includes("out of sight"), false)
        const drawn = await art.boundingBox()
        const written = await pane.boundingBox()
        assert.ok(drawn && written && drawn.width > 100)
        assert.ok(drawn.x >= written.x + written.width)

        await page.getByRole("button", { name: "Try again", exact: true }).click()
        const retries = () =>
          page.evaluate(
            () =>
              (window as unknown as { __fakeHostStartupRetries: number })
                .__fakeHostStartupRetries,
          )
        await waitFor(retries, (count) => count > 0, abort, "the host to be asked")
        await report(page, { revision: 2, state: "starting", step: "preparing" })
        await waitFor(
          () => page.getByRole("button", { name: "Claude", exact: true }).count(),
          (count) => count === 1,
          abort,
          "the agents to be offered again at once",
        )
        await waitFor(
          async () => (await heading.count()) + (await art.count()),
          (count) => count === 0,
          abort,
          "the failure and its art to leave",
        )
        assert.equal(await retries(), 1)
      },
    )
    assert.deepEqual(base.errors(), [])
  },
)
