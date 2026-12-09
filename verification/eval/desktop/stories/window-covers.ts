import assert from "node:assert/strict"
import { gateway, story } from "../../src/index.ts"
import { closeSettings, settingsPanel } from "../../src/window-settings.ts"
import { motionSwitch, overviewFold } from "../pages/covers.ts"

export default story(
  {
    rule: "COVER-001",
    scenario: "covers-opaque-across-motion-and-fold",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  async ({ people, abort }) => {
    const window = await people.owner.window("chromium")
    const page = window.page
    const motionBefore = await page.evaluate(() =>
      localStorage.getItem("nessa.desktop.motion"),
    )
    let motionFailures: readonly string[]
    try {
      motionFailures = await motionSwitch(page, abort)
    } finally {
      if (!abort.aborted) {
        const label =
          motionBefore === "full"
            ? "Full"
            : motionBefore === "reduced"
              ? "Reduced"
              : "System"
        await page
          .locator(`${settingsPanel} [data-setting="animations"]`)
          .getByText(label, { exact: true })
          .click({ timeout: 2_000 })
          .catch(() => undefined)
        const cleanupAbort = AbortSignal.any([abort, AbortSignal.timeout(2_000)])
        await closeSettings(page, cleanupAbort).catch(() => undefined)
      }
    }
    assert.deepEqual(motionFailures, [])

    const motionAfter = await page.evaluate(() =>
      localStorage.getItem("nessa.desktop.motion"),
    )
    assert.equal(motionAfter ?? "system", motionBefore ?? "system")

    const foldFailures = await overviewFold(page, abort)
    assert.deepEqual(foldFailures, [])
    assert.equal(await page.locator(".workspace-overview-layer[data-open]").count(), 0)
    assert.deepEqual(window.errors(), [])
  },
)
