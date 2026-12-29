import assert from "node:assert/strict"
import type { Page } from "playwright"
import type { CheckContext, WindowEngine } from "../src/api.ts"
import { waitFor } from "../src/index.ts"
import { startPreviewServer } from "../enterprise/preview-server.ts"

const PREVIEW = "/settings-preview.html?view=accounts&directory=listed&cloud="
const ROW = '[data-setting="who-can-unlock"]'
const NUMBER = "[data-account-key-number]"
const STEP_MS = 15_000
const NARROW_PX = 420

function within(abort: AbortSignal): AbortSignal {
  return AbortSignal.any([abort, AbortSignal.timeout(STEP_MS)])
}

async function rowSays(page: Page, words: string, abort: AbortSignal) {
  await waitFor(
    () => page.locator(ROW).innerText(),
    (text) => text.includes(words),
    within(abort),
    `the row says ${words}`,
  )
}

async function press(page: Page, name: string) {
  await page.getByRole("button", { name, exact: true }).click({ timeout: STEP_MS })
}

async function noDialog(page: Page, abort: AbortSignal) {
  await waitFor(
    () => page.locator('[data-slot="dialog"]').count(),
    (count) => count === 0,
    within(abort),
    "no dialog",
  )
}

async function approves(page: Page, abort: AbortSignal) {
  const dialog = page.locator("[data-account-key-approve]")
  await dialog.waitFor({ timeout: STEP_MS })
  await page.keyboard.press("Enter")
  await page.keyboard.press("Space")
  assert.equal(await dialog.count(), 1, "typing on does not answer")
  await page.keyboard.press("Escape")
  await noDialog(page, abort)
  await press(page, "Review…")
  await dialog.waitFor({ timeout: STEP_MS })
  await press(page, "Approve")
  await noDialog(page, abort)
  assert.equal(await page.locator('[data-setting="account-key-request"]').count(), 0)
}

async function unlocksAbove(page: Page, abort: AbortSignal) {
  await page.locator("[data-account-key-approve]").waitFor({ timeout: STEP_MS })
  await press(page, "Approve")
  const password = page.getByLabel("Password", { exact: true })
  await password.click({ timeout: STEP_MS })
  await password.fill("7391")
  await press(page, "Unlock")
  await noDialog(page, abort)
}

async function letsServersIn(page: Page, abort: AbortSignal) {
  await rowSays(page, "Nessa can’t read them", abort)
  await page.locator(`${ROW} [data-choice-trigger]`).click()
  await page.getByRole("menuitemradio", { name: "Me and Nessa" }).click()
  const question = page.locator("[data-let-servers-unlock]")
  await question.waitFor({ timeout: STEP_MS })
  await rowSays(page, "Nessa can’t read them", abort)
  await press(page, "Allow")
  await rowSays(page, "Our servers can unlock them", abort)
  await noDialog(page, abort)
}

async function opensHere(page: Page, abort: AbortSignal) {
  await rowSays(page, "locked on this computer", abort)
  await press(page, "Open them…")
  await press(page, "Ask my devices")
  await page.locator(NUMBER).waitFor({ timeout: STEP_MS })
  await press(page, "Yes, it’s the same")
  await noDialog(page, abort)
  await rowSays(page, "Nessa can’t read them", abort)
}

async function makesKeySlowly(page: Page, abort: AbortSignal) {
  const sync = page.getByRole("switch", { name: "Sync my artifacts" })
  await sync.waitFor({ timeout: STEP_MS })
  await sync.click()
  await press(page, "I understand")
  await page.evaluate(() => {
    const seen = () => {
      if (document.querySelector('[data-slot="dialog"]:not([data-account-key-only-you])'))
        document.title = "asked"
      requestAnimationFrame(seen)
    }
    seen()
  })
  await waitFor(
    () => sync.isChecked(),
    (on) => on,
    within(abort),
    "syncing on after slow answers",
  )
  assert.notEqual(await page.title(), "asked", "nothing more to ask, no second dialog")
}

async function makesKeyForSync(page: Page, abort: AbortSignal) {
  const sync = page.getByRole("switch", { name: "Sync my artifacts" })
  await sync.waitFor({ timeout: STEP_MS })
  assert.equal(await page.locator(ROW).count(), 0, "no key yet")
  await sync.click()
  await page.locator("[data-account-key-only-you]").waitFor({ timeout: STEP_MS })
  await press(page, "Cancel")
  await noDialog(page, abort)
  assert.equal(await sync.isChecked(), false, "nothing is synced without a yes")
  await sync.click()
  await press(page, "I understand")
  await page.locator('[data-vault-code="shown"]').waitFor({ timeout: STEP_MS })
  await press(page, "Cancel")
  await noDialog(page, abort)
  assert.equal(await sync.isChecked(), false, "no code, no syncing")
  await waitFor(
    () => sync.evaluate((each) => each === document.activeElement),
    (back) => back,
    within(abort),
    "the keyboard back on the switch",
  )
  await sync.click()
  await press(page, "I understand")
  const code = await page.locator("[data-recovery-code]").innerText({ timeout: STEP_MS })
  await press(page, "I’ve saved it")
  await page.getByRole("dialog").getByRole("textbox").fill(code)
  await press(page, "Confirm")
  await noDialog(page, abort)
  await waitFor(
    () => sync.isChecked(),
    (on) => on,
    within(abort),
    "syncing on",
  )
  await rowSays(page, "Nessa can’t read them", abort)
}

async function saysItWasThem(page: Page, abort: AbortSignal) {
  const dialog = page.locator("[data-account-key-replaced]")
  await dialog.waitFor({ timeout: STEP_MS })
  await page.keyboard.press("Enter")
  assert.equal(await dialog.count(), 1, "typing on does not answer")
  await page.keyboard.press("Escape")
  await noDialog(page, abort)
  await rowSays(page, "replaced the key", abort)
  await press(page, "Check…")
  await press(page, "No, take it back")
  await page.getByRole("dialog").getByRole("textbox").waitFor({ timeout: STEP_MS })
  await press(page, "Back")
  await press(page, "Yes, it was me")
  await noDialog(page, abort)
  await rowSays(page, "Nessa can’t read them", abort)
}

async function switchesWithoutTheOldCode(page: Page, abort: AbortSignal) {
  await press(page, "Switch…")
  await press(page, "I lost it")
  await page.locator('[data-new-recovery-code="lost"]').waitFor({ timeout: STEP_MS })
  await press(page, "Switch without it")
  await noDialog(page, abort)
  assert.equal(await page.locator('[data-setting="new-recovery-code"]').count(), 0)
}

async function removesOne(page: Page, abort: AbortSignal) {
  const computers = page.locator("[data-account-key-computer]")
  await press(page, "See all…")
  await computers.first().waitFor({ timeout: STEP_MS })
  assert.equal(await computers.count(), 3)
  assert.equal(
    await computers.first().getAttribute("data-account-key-computer"),
    "here",
    "this computer comes first",
  )
  await press(page, "Remove Mac mini")
  await page.getByRole("dialog").getByRole("textbox").fill("7KQM-0000")
  await press(page, "Remove")
  await page.getByRole("alert").waitFor({ timeout: STEP_MS })
  await page.getByRole("dialog").getByRole("textbox").fill("7KQM-4TXD-91RA-VH3E")
  await page.keyboard.press("Enter")
  await page
    .getByRole("dialog", { name: "Sign Mac mini out too?" })
    .waitFor({ timeout: STEP_MS })
  await press(page, "Sign out")
  await waitFor(
    () => computers.count(),
    (count) => count === 2,
    within(abort),
    "one computer fewer",
  )
  await press(page, "Done")
  await noDialog(page, abort)
}

type InWindow = Pick<CheckContext, "people" | "abort">

export const makingKeyInWindow = (engine: WindowEngine, context: InWindow) =>
  inPreview(engine, context, async (page, show) => {
    await show("library-offer&vault=no-code")
    await makesKeyForSync(page, context.abort)
    await show("library-offer&cloudWeather=slow")
    await makesKeySlowly(page, context.abort)
  })

export const replacingInWindow = (engine: WindowEngine, context: InWindow) =>
  inPreview(engine, context, async (page, show) => {
    await show("key-replaced")
    await saysItWasThem(page, context.abort)
    await show("key-new-code")
    await switchesWithoutTheOldCode(page, context.abort)
  })

export const removingInWindow = (engine: WindowEngine, context: InWindow) =>
  inPreview(engine, context, async (page, show) => {
    await show("limits-usage")
    await removesOne(page, context.abort)
  })

export const accountKeyInWindow = (engine: WindowEngine, context: InWindow) =>
  inPreview(engine, context, async (page, show) => {
    const { abort } = context
    await show("library-approve")
    await approves(page, abort)
    await letsServersIn(page, abort)
    await show("library-approve&vault=locked")
    await unlocksAbove(page, abort)
    await show("library-new-computer")
    await opensHere(page, abort)
    await page.setViewportSize({ width: NARROW_PX, height: 900 })
    const spill = await page.evaluate(
      () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
    )
    assert.ok(spill <= 0, `the page is ${spill}px too wide at ${NARROW_PX}`)
  })

async function inPreview(
  engine: WindowEngine,
  { people, abort }: InWindow,
  check: (page: Page, show: (cloud: string) => Promise<unknown>) => Promise<void>,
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
        const show = (cloud: string) =>
          page.goto(new URL(PREVIEW + cloud, preview.url).href, { timeout: 45_000 })
        await check(page, show)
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
