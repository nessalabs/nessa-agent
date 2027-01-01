import assert from "node:assert/strict"
import { startPreviewServer } from "../enterprise/preview-server.ts"
import type { CheckContext } from "../src/index.ts"
import { waitFor } from "../src/index.ts"
import { screens } from "./coherence-helpers/screens/small-window.mjs"
import { motionSettled } from "./pages/motion.ts"
import type { Engine } from "./sample-window.ts"

const STEP_MS = 30_000
const FIRST_LOAD_MS = 75_000

export async function smallestWindowHolds(
  engine: Engine,
  { people, abort }: Pick<CheckContext, "people" | "abort">,
) {
  const preview = await startPreviewServer(abort)
  try {
    const window = await people.owner.window(engine)
    const browser = window.page.context().browser()
    assert.ok(browser, "browser handle available")
    const first = await browser.newContext()
    try {
      const page = await first.newPage()
      for (const path of new Set(screens.map((screen) => screen.page.split("?")[0])))
        await page.goto(`${preview.url}${path}`, { timeout: FIRST_LOAD_MS })
    } finally {
      await first.close()
    }
    await Promise.all(
      screens.map(async (screen) => {
        const context = await browser.newContext({
          viewport: screen.size,
          reducedMotion: "reduce",
        })
        try {
          const page = await context.newPage()
          page.setDefaultTimeout(STEP_MS)
          await page.goto(`${preview.url}${screen.page}`)
          await page.locator(screen.ready).first().waitFor()
          await screen.open(page)
          await motionSettled(page, abort, `${screen.name} to settle`)
          await waitFor(
            () => screen.check(page),
            (findings: readonly string[]) => findings.length === 0,
            AbortSignal.any([abort, AbortSignal.timeout(STEP_MS)]),
            `${screen.name} to fit ${screen.size.width}x${screen.size.height}`,
          )
        } finally {
          await context.close()
        }
      }),
    )
  } finally {
    await preview.close()
  }
}
