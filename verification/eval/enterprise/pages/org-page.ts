import assert from "node:assert/strict"
import type { Page } from "playwright"
import { waitFor } from "../../src/index.ts"

const PAGE = "/enterprise-preview.html?state=served"
const SWITCH = '[data-enterprise="org"] [role="switch"]'
const ACTIONS = '[data-enterprise="org"] button[aria-label$=" actions"]'
const DIALOG = "[role=dialog]"

const until = (abort: AbortSignal, ms = 15_000) =>
  AbortSignal.any([abort, AbortSignal.timeout(ms)])

const states = (page: Page) =>
  page
    .locator(SWITCH)
    .evaluateAll((all) => all.map((each) => each.getAttribute("aria-checked")))

const active = (page: Page) =>
  page.evaluate(() => document.activeElement?.getAttribute("aria-label") ?? null)

async function openLeave(page: Page, abort: AbortSignal) {
  await page.locator(ACTIONS).focus()
  await page.keyboard.press("Enter")
  await page.getByRole("menuitem", { name: "Leave enterprise…" }).click()
  await waitFor(
    async () => (await page.locator(DIALOG).count()) === 1,
    (open) => open,
    until(abort),
    "the leave confirmation to open",
  )
}

async function focusBack(page: Page, abort: AbortSignal, what: string) {
  await waitFor(
    async () => /^.+ actions$/.test((await active(page)) ?? ""),
    (back) => back,
    until(abort),
    what,
  )
}

async function closed(page: Page, abort: AbortSignal, what: string) {
  await waitFor(
    async () => (await page.locator(DIALOG).count()) === 0,
    (gone) => gone,
    until(abort),
    what,
  )
}

export async function exerciseOrgPage(
  page: Page,
  baseUrl: string,
  abort: AbortSignal,
  engine: string,
) {
  const errors: string[] = []
  page.on("pageerror", (error) => errors.push(error.message))
  await page.goto(new URL(PAGE, baseUrl).href, { timeout: 60_000 })
  await page.locator("[data-organization]").first().waitFor({ timeout: 30_000 })
  assert.equal(
    await page.locator("[data-organization] button.teams-item").count(),
    1,
    `${engine}: only your own organization opens`,
  )
  await page.locator("[data-organization] button.teams-item").click()
  await page.locator(SWITCH).first().waitFor({ timeout: 15_000 })
  assert.deepEqual(await states(page), ["true", "true", "true"], `${engine}: rule read`)

  await page.locator(SWITCH).first().click()
  await waitFor(
    async () => (await page.locator(`${SWITCH}:disabled`).count()) === 0,
    (idle) => idle,
    until(abort),
    `${engine}: the save and its reread to settle`,
  )
  assert.deepEqual(
    await states(page),
    ["false", "true", "true"],
    `${engine}: the saved rule stays shown after the reread`,
  )

  await openLeave(page, abort)
  await page.getByRole("button", { name: "Cancel" }).click()
  await closed(page, abort, `${engine}: Cancel to close the confirmation`)
  await focusBack(
    page,
    abort,
    `${engine}: focus returns to the actions button after Cancel`,
  )
  assert.equal(await page.locator('[data-enterprise="org"]').count(), 1)

  await openLeave(page, abort)
  await page.keyboard.press("Escape")
  await closed(page, abort, `${engine}: Escape to close the confirmation`)
  await focusBack(
    page,
    abort,
    `${engine}: focus returns to the actions button after Escape`,
  )
  assert.equal(await page.locator('[data-enterprise="org"]').count(), 1)

  await openLeave(page, abort)
  await page.getByRole("button", { name: "Leave", exact: true }).click()
  await page.locator('[data-enterprise="served"]').waitFor({ timeout: 15_000 })
  assert.equal(
    await page.locator('[data-enterprise="org"]').count(),
    0,
    `${engine}: a leave takes the person back to the enterprise page`,
  )
  assert.deepEqual(errors, [], `${engine}: no uncaught page errors`)
}
