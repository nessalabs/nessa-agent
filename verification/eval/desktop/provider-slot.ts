import assert from "node:assert/strict"
import type { Page } from "playwright"
import type { CheckContext, WindowEngine } from "../src/api.ts"
import { waitFor } from "../src/index.ts"
import { FIRST_PAGE_MS, startPreviewServer } from "../enterprise/preview-server.ts"

const SLOT_PREVIEW = "/issue-provider-preview.html?view=slot"
const STEP_MS = 15_000

type SlotSeen = { readonly calls: readonly string[]; readonly closes: readonly string[] }

function within(abort: AbortSignal): AbortSignal {
  return AbortSignal.any([abort, AbortSignal.timeout(STEP_MS)])
}

async function seen(page: Page): Promise<SlotSeen> {
  return page.evaluate(() => (window as unknown as { slotSeen: SlotSeen }).slotSeen)
}

async function checkSlot(page: Page, abort: AbortSignal) {
  const slot = page.locator("section.issue-provider-slot")
  const frame = slot.locator("iframe")
  await waitFor(
    () => frame.count(),
    (count) => count === 1,
    within(abort),
    "the slot's frame",
  )
  const src = (await frame.getAttribute("src")) ?? ""
  assert.notEqual(new URL(src, page.url()).origin, new URL(page.url()).origin)
  const inner = frame.contentFrame().locator("iframe").contentFrame()
  const body = inner.locator("body")
  await waitFor(
    () => body.getAttribute("data-slot-state"),
    (state) => state === "shown",
    within(abort),
    "the provider page to take its input",
  )
  assert.equal(await inner.locator("#key").textContent(), "ATL-142")
  const policy = await frame
    .contentFrame()
    .locator('meta[http-equiv="Content-Security-Policy"]')
    .getAttribute("content")
  assert.match(policy ?? "", /connect-src 'none'/, "the page may reach no network")
  await waitFor(
    async () => {
      const outer = await slot.boundingBox()
      const content = await body.boundingBox()
      return outer && content ? Math.abs(outer.height - content.height) : Number.NaN
    },
    (gap) => gap <= 1,
    within(abort),
    "the slot to take the height its page asks for",
  )
  assert.equal(
    await page.evaluate(() => {
      const section = document.querySelector("section.issue-provider-slot")
      return section ? getComputedStyle(section).marginTop : ""
    }),
    "26px",
  )
  await inner.locator("#react").click()
  await waitFor(
    () => inner.locator("#react").getAttribute("aria-pressed"),
    (pressed) => pressed === "true",
    within(abort),
    "the reaction to come back applied",
  )
  assert.equal(await inner.locator("#count").textContent(), "3")
  assert.deepEqual((await seen(page)).calls, ["provider_react"])
  assert.deepEqual((await seen(page)).closes, [])
  await page
    .getByRole("navigation", { name: "Where you are" })
    .getByRole("button")
    .first()
    .click()
  await waitFor(
    () => slot.count(),
    (count) => count === 0,
    within(abort),
    "the slot gone with its issue",
  )
  await waitFor(
    async () => (await seen(page)).closes.length,
    (closes) => closes === 1,
    within(abort),
    "the page instance closed once",
  )
}

export async function providerSlotInWindow(
  engine: WindowEngine,
  { people, abort }: Pick<CheckContext, "people" | "abort">,
) {
  const preview = await startPreviewServer(abort)
  try {
    const window = await people.owner.window(engine)
    try {
      const browser = window.page.context().browser()
      assert.ok(browser, "browser handle available")
      for (const theme of ["dark", "light"] as const) {
        const context = await browser.newContext({
          viewport: { width: 960, height: 720 },
        })
        try {
          const page = await context.newPage()
          const errors: string[] = []
          page.on("pageerror", (error) => errors.push(error.message))
          await page.goto(new URL(SLOT_PREVIEW, preview.url).href, {
            timeout: FIRST_PAGE_MS,
          })
          await page.evaluate(
            (dark) => document.documentElement.classList.toggle("dark", dark),
            theme === "dark",
          )
          await checkSlot(page, abort)
          assert.deepEqual(errors, [], "no uncaught page errors")
        } finally {
          await context.close()
        }
      }
    } finally {
      await window.close()
    }
  } finally {
    await preview.close()
  }
}
