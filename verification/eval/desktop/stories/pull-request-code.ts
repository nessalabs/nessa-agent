import assert from "node:assert/strict"
import type { Page } from "playwright"
import { startPreviewServer } from "../../enterprise/preview-server.ts"
import { gateway, story } from "../../src/index.ts"

const PAGE = "/desktop.html"
const LARGE = "Give each running job a lease"
const LONG_NUMBERS = "services/scheduler/tests/scheduler.test.ts"
const HELD_BACK = [
  ["pnpm-lock.yaml", "GitHub doesn’t send changes this large."],
  [
    "services/scheduler/fixtures/recorded-day.jsonl",
    "The rest is too long to show here.",
  ],
] as const
const STEP_MS = 20_000

async function lineNumbers(page: Page, path: string) {
  const file = page.locator(`[data-slot=diff-file][data-path="${path}"]`)
  await file.evaluate((section) => section.scrollIntoView({ block: "start" }))
  const numbers = file.locator("[data-column-number]")
  await numbers.first().waitFor()
  return numbers.evaluateAll((cells) =>
    cells.map((cell) => ({
      digits: cell.textContent?.trim().length ?? 0,
      over: cell.scrollWidth - cell.clientWidth,
      top: cell.getBoundingClientRect().top,
      left: cell.getBoundingClientRect().left,
    })),
  )
}

export default story(
  {
    rule: "GHPAGE-003",
    scenario: "a-large-pull-request-read-in-the-app",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  async ({ people, abort }) => {
    const preview = await startPreviewServer(abort)
    try {
      const window = await people.owner.window("chromium")
      try {
        const browser = window.page.context().browser()
        assert.ok(browser, "browser handle available")
        const context = await browser.newContext({
          viewport: { width: 1440, height: 900 },
        })
        try {
          const page = await context.newPage()
          page.setDefaultTimeout(STEP_MS)
          await page.goto(new URL(PAGE, preview.url).href, { timeout: 45_000 })
          await page.getByLabel("Show places").first().click()
          await page
            .getByRole("button", { name: /^Issues/ })
            .first()
            .click()
          await page.getByRole("button", { name: "Pull requests" }).click()
          await page.getByText(LARGE).first().click()
          const seeCode = page.getByRole("button", { name: /^Code, / })
          await seeCode.click()
          await page.locator("[data-changes-view]").waitFor()
          assert.equal(await seeCode.count(), 0, "the code replaces the pull request")

          await page.getByText("271 files").first().waitFor()
          for (const layout of ["Unified", "Split"]) {
            await page.getByRole("button", { name: layout, exact: true }).click()
            const cells = await lineNumbers(page, LONG_NUMBERS)
            assert.ok(
              cells.some(({ digits }) => digits === 6),
              `${layout}: six digits`,
            )
            assert.deepEqual(
              cells.filter(({ over }) => over > 0),
              [],
              `${layout}: every number fits its column`,
            )
            const places = new Set(
              cells.map(({ top, left }) => `${Math.round(top)}:${left}`),
            )
            assert.equal(places.size, cells.length, `${layout}: no two on one spot`)
            process.stderr.write(
              `pull-request-code ${layout}: ${cells.length} line numbers, none over its column\n`,
            )
          }

          for (const [path, reason] of HELD_BACK) {
            const file = page.locator(`[data-slot=diff-file][data-path="${path}"]`)
            await file.evaluate((section) => section.scrollIntoView({ block: "end" }))
            await file.getByText(reason).waitFor()
          }

          await page.setViewportSize({ width: 900, height: 700 })
          const split = await page
            .getByRole("button", { name: "Split", exact: true })
            .boundingBox()
          const close = await page.getByRole("button", { name: "Close" }).boundingBox()
          assert.ok(split && close, "the layout switch and Close are drawn")
          assert.ok(
            split.x + split.width <= close.x,
            `at 900 with the files open, Split ends at ${split.x + split.width} and Close starts at ${close.x}`,
          )

          await page.keyboard.press("Escape")
          await page.locator("[data-changes-view]").waitFor({ state: "detached" })
          await seeCode.waitFor()
          assert.ok(
            await seeCode.evaluate((button) => button === document.activeElement),
            "Code has the focus again",
          )
        } finally {
          await context.close()
        }
      } finally {
        await window.close()
      }
    } finally {
      await preview.close()
    }
  },
)
