import assert from "node:assert/strict"
import type { CheckContext, WindowEngine } from "../src/api.ts"
import { waitFor } from "../src/index.ts"
import { FIRST_PAGE_MS, startPreviewServer } from "../enterprise/preview-server.ts"

const PREVIEW = "/devices-preview.html?view=machines&answer=unsaved"
const PHONE = "[data-devices-introduced]"
const UNSAVED = '[data-allow-phone-state="unsaved"]'
const STEP_MS = 15_000

function within(abort: AbortSignal): AbortSignal {
  return AbortSignal.any([abort, AbortSignal.timeout(STEP_MS)])
}

export async function allowLastPhoneInWindow(
  engine: WindowEngine,
  { people, abort }: CheckContext,
): Promise<void> {
  const preview = await startPreviewServer(abort)
  try {
    const window = await people.owner.window(engine)
    try {
      const browser = window.page.context().browser()
      assert.ok(browser, "browser handle available")
      const context = await browser.newContext({ viewport: { width: 1280, height: 860 } })
      try {
        const page = await context.newPage()
        const errors: string[] = []
        page.on("pageerror", (error) => errors.push(error.message))
        await page.goto(new URL(PREVIEW, preview.url).href, { timeout: FIRST_PAGE_MS })
        await page.locator(PHONE).click({ timeout: STEP_MS })
        await page.locator("[data-allow-phone-always]").click({ timeout: STEP_MS })
        await page
          .locator('[data-allow-phone-action="allow"]')
          .click({ timeout: STEP_MS })
        await waitFor(
          async () => ({
            phones: await page.locator(PHONE).count(),
            said: await page.locator(`${UNSAVED} [data-allow-phone-said]`).isVisible(),
          }),
          ({ phones, said }) => phones === 0 && said,
          within(abort),
          "the phone gone from the list and the unsaved choice said",
        )
        await page
          .locator(`${UNSAVED} [data-allow-phone-action="close"]`)
          .click({ timeout: STEP_MS })
        await waitFor(
          () => page.locator("[data-allow-phone]").count(),
          (count) => count === 0,
          within(abort),
          "the dialog closed",
        )
        assert.deepEqual(errors, [], "no uncaught page errors")
      } finally {
        await context.close()
      }
    } finally {
      await window.close()
    }
  } finally {
    await preview.close()
  }
}
