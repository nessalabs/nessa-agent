import type { Page } from "playwright"
import { waitFor } from "./wait.ts"

const CATEGORY = ".settings-nav-item"
export const settingsTab = '.settings-tabs [role="tab"]'
const PANEL = "#settings-panel"
const OPEN_KEY = "ControlOrMeta+Comma"
const LOOK_MS = 1_000

export const settingsPanel = PANEL

export async function openSettings(
  page: Page,
  abort: AbortSignal,
  category: string,
): Promise<void> {
  const item = page.locator(CATEGORY, { hasText: category })
  await waitFor(
    async () => {
      if (await item.isVisible()) return true
      await page.keyboard.press(OPEN_KEY)
      return item
        .waitFor({ timeout: LOOK_MS })
        .then(() => true)
        .catch(() => false)
    },
    (shown) => shown,
    abort,
    `Settings to open on ${category}`,
  )
  await item.click()
  await waitFor(
    () => item.getAttribute("aria-current"),
    (current) => current !== null && current !== "false",
    abort,
    `Settings to show ${category}`,
  )
}

export async function openSettingsTab(
  page: Page,
  abort: AbortSignal,
  category: string,
  tab: string,
): Promise<void> {
  await openSettings(page, abort, category)
  const item = page.locator(settingsTab, { hasText: tab })
  await waitFor(
    () =>
      item
        .click({ timeout: LOOK_MS })
        .then(() => item.getAttribute("aria-selected"))
        .catch(() => null),
    (selected) => selected === "true",
    abort,
    `the ${tab} tab of ${category}`,
  )
}

export async function advancedMode(page: Page, abort: AbortSignal): Promise<void> {
  await openSettingsTab(page, abort, "Advanced", "Mode")
  const toggle = page.locator(PANEL).getByRole("switch", { name: "Advanced mode" })
  await waitFor(
    async () => {
      if (await toggle.isChecked({ timeout: LOOK_MS })) return true
      await toggle.click({ timeout: LOOK_MS })
      return toggle.isChecked({ timeout: LOOK_MS })
    },
    (on) => on,
    abort,
    "Advanced mode to turn on",
  )
}
