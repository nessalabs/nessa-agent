import assert from "node:assert/strict"
import type { Page } from "playwright"
import type { CheckContext, WindowEngine } from "../src/api.ts"
import { waitFor } from "../src/index.ts"
import { FIRST_PAGE_MS, startPreviewServer } from "../enterprise/preview-server.ts"

const PREVIEW = "/settings-preview.html?view=accounts&directory=listed&cloud=limits-usage"
const FIGURE = "[data-usage-figure]"
const SYNC = '[data-setting="cloud-sync"]'
const STEP_MS = 15_000
const NARROW_PX = 420

function within(abort: AbortSignal): AbortSignal {
  return AbortSignal.any([abort, AbortSignal.timeout(STEP_MS)])
}

async function figures(page: Page) {
  return page.locator(FIGURE).evaluateAll((all) =>
    all.map((each) => {
      const { top, right } = each.getBoundingClientRect()
      return {
        id: each.getAttribute("data-usage-figure"),
        text: (each.textContent ?? "").replace(/\s+/g, " ").trim(),
        top: Math.round(top),
        right,
      }
    }),
  )
}

async function cardRight(page: Page): Promise<number> {
  const box = await page.locator(SYNC).boundingBox()
  assert.ok(box, "the sync row is drawn")
  return box.x + box.width
}

async function placesHold(page: Page, abort: AbortSignal) {
  const wait = page.locator(`[data-cloud-usage="reading"]`)
  await waitFor(
    () => wait.count(),
    (count) => count === 1,
    within(abort),
    "usage being read",
  )
  const before = await page.locator(SYNC).boundingBox()
  await waitFor(
    () => page.locator(`[data-cloud-usage="read"]`).count(),
    (count) => count === 1,
    within(abort),
    "usage read",
  )
  const after = await page.locator(SYNC).boundingBox()
  assert.ok(before && after, "the sync row is drawn throughout")
  assert.ok(
    Math.abs(before.y - after.y) < 1,
    `the row below moved from ${before.y} to ${after.y}`,
  )
}

export async function planUsageInWindow(
  engine: WindowEngine,
  { people, abort }: Pick<CheckContext, "people" | "abort">,
) {
  const preview = await startPreviewServer(abort)
  try {
    const window = await people.owner.window(engine)
    try {
      const browser = window.page.context().browser()
      assert.ok(browser, "browser handle available")
      const context = await browser.newContext({ viewport: { width: 1280, height: 900 } })
      try {
        const page = await context.newPage()
        const errors: string[] = []
        page.on("pageerror", (error) => errors.push(error.message))
        const url = new URL(PREVIEW, preview.url).href
        await page.goto(`${url}&cloudWeather=slow`, { timeout: FIRST_PAGE_MS })
        await placesHold(page, abort)

        await page.goto(url, { timeout: FIRST_PAGE_MS })
        const row = page.locator('[data-setting="nessa-cloud"]')
        await waitFor(
          () => row.innerText(),
          (text) => text.includes("· Free plan"),
          within(abort),
          "the plan on the account's line",
        )
        const wide = await figures(page)
        assert.deepEqual(
          wide.map(({ id, text }) => [id, text]),
          [
            ["published", "Published7 of 10"],
            ["live", "Live time12 of 20 hours"],
            ["stored", "Storage140 of 250 MB"],
          ],
        )
        assert.equal(new Set(wide.map(({ top }) => top)).size, 1, "one row when wide")

        const sync = page.getByRole("switch", { name: "Sync my artifacts" })
        await sync.focus()
        await page.keyboard.press("Space")
        await waitFor(
          async () => ({
            stored: (await figures(page))[2]?.text,
            on: await sync.isChecked(),
            rests: (await sync.getAttribute("aria-disabled")) === "true",
            focused: await sync.evaluate((each) => each === document.activeElement),
          }),
          (now) =>
            now.stored === "Storage0 of 250 MB" && !now.on && !now.rests && now.focused,
          within(abort),
          "syncing off and nothing stored",
        )

        await page.setViewportSize({ width: NARROW_PX, height: 900 })
        await waitFor(
          async () => {
            const edge = await cardRight(page)
            const all = await figures(page)
            return all
              .filter(({ right }) => right > edge)
              .map(({ id, right }) => `${id} ends at ${right}, past the card's ${edge}`)
          },
          (past) => past.length === 0,
          within(abort),
          "every figure to fit the narrow card",
        )
        const spill = await page.evaluate(
          () => document.documentElement.scrollWidth - innerWidth,
        )
        assert.ok(spill <= 0, `the page is ${spill}px too wide at ${NARROW_PX}`)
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
