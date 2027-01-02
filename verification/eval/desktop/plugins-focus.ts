import assert from "node:assert/strict"
import type { Page } from "playwright"
import type { CheckContext, WindowEngine } from "../src/api.ts"
import { waitFor } from "../src/index.ts"
import { FIRST_PAGE_MS, startPreviewServer } from "../enterprise/preview-server.ts"

const PLUGINS_PREVIEW = "/settings-preview.html?view=plugins"
const KEYBOARD_CARD = "mcpServer:name:github"
const HEADING_ID = "settings-heading"
const MOST_TABS = 60
const STEP_MS = 15_000

type Focused = {
  readonly id: string
  readonly openOf: string | null
  readonly crumb: string | null
  readonly text: string
}

function within(abort: AbortSignal): AbortSignal {
  return AbortSignal.any([abort, AbortSignal.timeout(STEP_MS)])
}

function openButton(card: string): string {
  return `[data-plugin="${card}"] [data-slot="plugin-tile"]`
}

async function focused(page: Page): Promise<Focused> {
  return page.evaluate(() => {
    const active = document.activeElement
    const open = active?.closest('[data-slot="plugin-tile"]')
    return {
      id: active?.id ?? "",
      openOf: open?.closest("[data-plugin]")?.getAttribute("data-plugin") ?? null,
      crumb: active?.closest('[data-slot="breadcrumb"]')
        ? (active.textContent ?? "").trim()
        : null,
      text: (active?.textContent ?? "").trim().slice(0, 80),
    }
  })
}

async function pressUntil(
  page: Page,
  key: "Tab" | "Shift+Tab",
  reached: (now: Focused) => boolean,
  what: string,
): Promise<number> {
  for (let presses = 1; presses <= MOST_TABS; presses += 1) {
    await page.keyboard.press(key)
    if (reached(await focused(page))) return presses
  }
  assert.fail(`${what}: not reached in ${MOST_TABS} presses of ${key}`)
}

async function headingFocused(
  page: Page,
  card: string,
  abort: AbortSignal,
  how: string,
): Promise<string> {
  await waitFor(
    () => page.locator(`[data-plugin-page="${card}"]`).count(),
    (count) => count === 1,
    within(abort),
    `${how}: the page of ${card}`,
  )
  const name = await page.locator(`#${HEADING_ID}`).innerText()
  const now = await waitFor(
    () => focused(page),
    (active) => active.id === HEADING_ID,
    within(abort),
    `${how}: focus on #${HEADING_ID}`,
  )
  assert.equal(now.text, name, `${how}: the focused heading names the page`)
  return name
}

async function cardFocused(
  page: Page,
  card: string,
  abort: AbortSignal,
  how: string,
): Promise<void> {
  await waitFor(
    () => focused(page),
    (active) => active.openOf === card,
    within(abort),
    `${how}: focus back on the open button of ${card}`,
  )
}

async function byKeyboard(page: Page, engine: WindowEngine, abort: AbortSignal) {
  await page
    .getByRole("searchbox", { name: "Search plugins" })
    .or(page.getByLabel("Search plugins"))
    .first()
    .click()
  const tabs = await pressUntil(
    page,
    "Tab",
    (now) => now.openOf === KEYBOARD_CARD,
    `Tab to ${openButton(KEYBOARD_CARD)}`,
  )
  await page.keyboard.press("Enter")
  const name = await headingFocused(page, KEYBOARD_CARD, abort, "keyboard Enter")
  process.stderr.write(
    `plugins-focus ${engine}: keyboard Tab x${tabs} to ${KEYBOARD_CARD}, Enter -> activeElement #${HEADING_ID} "${name}"\n`,
  )
  const back = await pressUntil(
    page,
    "Shift+Tab",
    (now) => now.crumb === "Plugins",
    "Shift+Tab to the breadcrumb's Plugins step",
  )
  await page.keyboard.press("Enter")
  await cardFocused(page, KEYBOARD_CARD, abort, "keyboard Back")
  process.stderr.write(
    `plugins-focus ${engine}: keyboard Shift+Tab x${back} to breadcrumb "Plugins", Enter -> activeElement ${openButton(KEYBOARD_CARD)}\n`,
  )
}

async function byMouse(page: Page, engine: WindowEngine, abort: AbortSignal) {
  const cards = await page
    .locator("[data-plugin]")
    .evaluateAll((all) => all.map((card) => card.getAttribute("data-plugin") ?? ""))
  const card = cards.find((id) => id !== "" && id !== KEYBOARD_CARD)
  assert.ok(card, `a second card besides ${KEYBOARD_CARD}: ${cards.join(", ")}`)
  await page.locator(openButton(card)).click()
  const name = await headingFocused(page, card, abort, "mouse open")
  process.stderr.write(
    `plugins-focus ${engine}: mouse click ${card} -> activeElement #${HEADING_ID} "${name}"\n`,
  )
  await page
    .getByRole("navigation", { name: "Breadcrumb" })
    .getByRole("button", { name: "Plugins", exact: true })
    .click()
  await cardFocused(page, card, abort, "mouse Back")
  process.stderr.write(
    `plugins-focus ${engine}: mouse click breadcrumb "Plugins" -> activeElement ${openButton(card)}\n`,
  )
}

export async function pluginsFocusInWindow(
  engine: WindowEngine,
  { people, abort }: Pick<CheckContext, "people" | "abort">,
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
        const errors: string[] = []
        page.on("pageerror", (error) => errors.push(error.message))
        await page.goto(new URL(PLUGINS_PREVIEW, preview.url).href, {
          timeout: FIRST_PAGE_MS,
        })
        await waitFor(
          () => page.locator(openButton(KEYBOARD_CARD)).count(),
          (count) => count === 1,
          within(abort),
          `the ${KEYBOARD_CARD} card`,
        )
        await byKeyboard(page, engine, abort)
        await byMouse(page, engine, abort)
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
