import assert from "node:assert/strict"
import type { Locator, Page } from "playwright"
import { FIRST_PAGE_MS, startPreviewServer } from "../enterprise/preview-server.ts"
import type { CheckContext, WindowEngine } from "../src/api.ts"
import { waitFor } from "../src/index.ts"

const PAGE = "/desktop.html"
const LARGE = "Give each running job a lease"
const GUIDED = "Show the whole hero image on phones"
const LONG_NUMBERS = "services/scheduler/tests/scheduler.test.ts"
const HELD_BACK = [
  ["pnpm-lock.yaml", "GitHub doesn’t send changes this large."],
  [
    "services/scheduler/fixtures/recorded-day.jsonl",
    "The rest is too long to show here.",
  ],
] as const
const STEP_MS = 20_000

async function lineNumbers(page: Page, path: string, abort: AbortSignal) {
  const file = page.locator(`[data-slot=diff-file][data-path="${path}"]`)
  await file.evaluate((section) => section.scrollIntoView({ block: "start" }))
  const numbers = file.locator("[data-column-number]")
  await numbers.first().waitFor()
  return waitFor(
    () =>
      numbers.evaluateAll((cells) =>
        cells.map((cell) => {
          const { top, left, height } = cell.getBoundingClientRect()
          return {
            digits: cell.textContent?.trim().length ?? 0,
            over: cell.scrollWidth - cell.clientWidth,
            top,
            left,
            height,
          }
        }),
      ),
    (cells) => cells.length > 0 && cells.every(({ height }) => height > 0),
    abort,
    "every line number to be drawn",
  )
}

type Context = Pick<CheckContext, "people" | "abort">

async function withLargePull(
  engine: WindowEngine,
  { people, abort }: Context,
  look: (page: Page, seeCode: Locator) => Promise<void>,
  { title, files } = { title: LARGE, files: "271 files" },
) {
  const preview = await startPreviewServer(abort)
  try {
    const window = await people.owner.window(engine)
    try {
      const browser = window.page.context().browser()
      assert.ok(browser, "browser handle available")
      const context = await browser.newContext({
        viewport: { width: 1440, height: 900 },
      })
      try {
        const page = await context.newPage()
        page.setDefaultTimeout(STEP_MS)
        await page.goto(new URL(PAGE, preview.url).href, { timeout: FIRST_PAGE_MS })
        await page.getByLabel("Show places").first().click()
        await page
          .getByRole("button", { name: /^Issues/ })
          .first()
          .click()
        await page.getByRole("button", { name: "Pull requests" }).click()
        await page.getByText(title).first().click()
        const seeCode = page.getByRole("button", { name: /^Code, / })
        await seeCode.click()
        await page.locator("[data-changes-view]").waitFor()
        assert.equal(await seeCode.count(), 0, "the code replaces the pull request")

        await page.getByText(files).first().waitFor()
        await look(page, seeCode)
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

export function pullRequestLineNumbers(engine: WindowEngine, context: Context) {
  return withLargePull(engine, context, async (page) => {
    for (const layout of ["Unified", "Split"]) {
      await page.getByRole("button", { name: layout, exact: true }).click()
      const cells = await lineNumbers(page, LONG_NUMBERS, context.abort)
      assert.ok(
        cells.some(({ digits }) => digits === 6),
        `${layout}: six digits`,
      )
      assert.deepEqual(
        cells.filter(({ over }) => over > 0),
        [],
        `${layout}: every number fits its column`,
      )
      const places = new Set(cells.map(({ top, left }) => `${Math.round(top)}:${left}`))
      assert.equal(places.size, cells.length, `${layout}: no two on one spot`)
      process.stderr.write(
        `pull-request-code ${engine} ${layout}: ${cells.length} line numbers, none over its column\n`,
      )
    }
  })
}

export function pullRequestCode(engine: WindowEngine, context: Context) {
  return withLargePull(engine, context, async (page, seeCode) => {
    const tree = page.locator("[data-slot=file-tree]")
    const passed = () =>
      tree.evaluate((held) =>
        Math.max(
          ...[...(held.firstElementChild?.shadowRoot?.querySelectorAll("*") ?? [])].map(
            (node) => node.scrollTop,
          ),
        ),
      )
    await tree.hover()
    await page.mouse.wheel(0, 400)
    await waitFor(
      passed,
      (top) => top > 0,
      context.abort,
      "the wheel to move the file list",
    )
    await page.mouse.wheel(0, -800)
    await waitFor(passed, (top) => top === 0, context.abort, "the wheel to move it back")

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
  })
}

export async function pullRequestGuide(engine: WindowEngine, context: Context) {
  const ask = async (page: Page, offer: string) => {
    await page.getByRole("button", { name: "Guide", exact: true }).click()
    await page.getByRole("button", { name: offer }).focus()
    await page.keyboard.press("Enter")
    const chat = page.getByRole("button", { name: "Open chat" })
    await chat.waitFor()
    assert.ok(
      await chat.evaluate((button) => button === document.activeElement),
      "the button that takes its place keeps the focus",
    )
    assert.equal(
      await page.getByRole("button", { name: offer }).count(),
      0,
      "a second agent cannot be asked",
    )
    assert.equal(
      await page.locator("[data-changes-view]").count(),
      1,
      "the pull request's code stays open",
    )
    await chat.waitFor({ state: "detached" })
    await page.locator("[data-slot=change-guide-part]").first().waitFor()
    assert.equal(await page.getByRole("button", { name: offer }).count(), 0)
  }
  await withLargePull(engine, context, (page) => ask(page, "Create guide"))
  await withLargePull(engine, context, (page) => ask(page, "Update guide"), {
    title: GUIDED,
    files: "2 files",
  })
}
