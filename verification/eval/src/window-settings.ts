import type { Locator, Page } from "playwright"
import { waitFor } from "./wait.ts"

const CATEGORY = ".settings-nav-item:not(.settings-result)"
const TABS = ".settings-tabs"
const OPEN_KEY = "ControlOrMeta+Comma"
export const LOOK_MS = 1_000

export const settingsPanel = "#settings-panel"

const exactly = (label: string) =>
  new RegExp(`^\\s*${label.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}\\s*$`)

export async function within<T>(look: Promise<T>, otherwise: T): Promise<T> {
  try {
    return await look
  } catch (error) {
    if (error instanceof Error && error.name === "TimeoutError") return otherwise
    throw error
  }
}

function category(page: Page, name: string): Locator {
  return page.locator(CATEGORY).filter({ hasText: exactly(name) })
}

export async function openSettings(
  page: Page,
  abort: AbortSignal,
  name: string,
): Promise<void> {
  const item = category(page, name)
  await waitFor(
    async () => {
      if (!(await item.isVisible())) {
        await page.keyboard.press(OPEN_KEY)
        const shown = await within(
          item.waitFor({ timeout: LOOK_MS }).then(() => true),
          false,
        )
        if (!shown) return null
      }
      return within(
        item
          .click({ timeout: LOOK_MS })
          .then(() => item.getAttribute("aria-current", { timeout: LOOK_MS })),
        null,
      )
    },
    (current) => current === "page",
    abort,
    `Settings to show ${name}`,
  )
}

export async function openSettingsTab(
  page: Page,
  abort: AbortSignal,
  name: string,
  tab: string,
): Promise<void> {
  const cat = category(page, name)
  const item = page.locator(TABS).getByRole("tab", { name: tab, exact: true })
  await waitFor(
    async () => {
      const current = (await cat.isVisible())
        ? await within(cat.getAttribute("aria-current", { timeout: LOOK_MS }), null)
        : null
      if (current !== "page") {
        await openSettings(page, abort, name)
      }
      return within(
        item
          .click({ timeout: LOOK_MS })
          .then(() => item.getAttribute("aria-selected", { timeout: LOOK_MS })),
        null,
      )
    },
    (selected) => selected === "true",
    abort,
    `the ${tab} tab of ${name}`,
  )
}

export async function advancedMode(page: Page, abort: AbortSignal): Promise<void> {
  await openSettingsTab(page, abort, "Advanced", "Mode")
  const toggle = page
    .locator(settingsPanel)
    .getByRole("switch", { name: "Advanced mode", exact: true })
  const before = await waitFor(
    () => within(toggle.isChecked({ timeout: LOOK_MS }), undefined),
    (checked) => checked !== undefined,
    abort,
    "the Advanced mode switch",
  )
  if (!before) await toggle.click()
  await waitFor(
    () => toggle.isChecked(),
    (on) => on,
    abort,
    "Advanced mode to turn on",
  )
}

export async function closeSettings(page: Page, abort: AbortSignal): Promise<void> {
  await page.getByRole("button", { name: "Back to nessa Studio" }).first().click()
  const panel = page.locator(settingsPanel)
  await waitFor(
    () => panel.count(),
    (count) => count === 0,
    abort,
    "Settings to close",
  )
}
