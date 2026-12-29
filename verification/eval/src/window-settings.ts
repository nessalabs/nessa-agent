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

const SCOPE = ".settings-scope"

const PAGE_SCOPE: Readonly<Record<string, string>> = {
  "Installed agents": "agents",
  "MCP servers": "agents",
  Gateways: "agents",
  Webhooks: "agents",
  People: "teams",
  Groups: "teams",
  Details: "teams",
  "Usage and limits": "teams",
  Company: "teams",
}

const TAB_PAGE: Readonly<Record<string, string>> = {
  Agents: "Installed agents",
  "MCP servers": "MCP servers",
  Accounts: "Accounts",
  "Linked devices": "Devices",
  Gateways: "Gateways",
  Webhooks: "Webhooks",
  Groups: "Groups",
  "Usage and limits": "Usage and limits",
}

function category(page: Page, name: string): Locator {
  return page.locator(CATEGORY).filter({ hasText: exactly(name) })
}

function scopeButton(page: Page, id: string): Locator {
  return page.locator(`${SCOPE}[data-scope="${id}"]`)
}

export async function openSettings(
  page: Page,
  abort: AbortSignal,
  name: string,
): Promise<void> {
  const home = Object.hasOwn(PAGE_SCOPE, name) ? PAGE_SCOPE[name] : "general"
  const item = category(page, name)
  await waitFor(
    async () => {
      if (!(await item.isVisible())) {
        if ((await page.locator(".settings").count()) === 0) {
          await page.keyboard.press(OPEN_KEY)
        }
        const listed = await within(scopeButton(page, home).isVisible(), false)
        const targetScope = scopeButton(page, listed ? home : "general")
        if (await within(targetScope.isVisible(), false)) {
          const selected = await within(
            targetScope.getAttribute("aria-selected", { timeout: LOOK_MS }),
            null,
          )
          if (selected !== "true") {
            await within(targetScope.click({ timeout: LOOK_MS }), undefined)
          }
        }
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

export async function openAddDevice(
  page: Page,
  abort: AbortSignal,
  kind: "gateway" | "phone" | "ssh",
): Promise<void> {
  await openSettings(page, abort, "Devices")
  await page.locator('[data-devices-action="add"]').click()
  await page.locator(`[data-devices-add="${kind}"]`).click()
}

export async function openSettingsTab(
  page: Page,
  abort: AbortSignal,
  name: string,
  tab: string,
): Promise<void> {
  const targetPage = Object.hasOwn(TAB_PAGE, tab) ? TAB_PAGE[tab] : name
  await openSettings(page, abort, targetPage)
  const tabs = page.locator(TABS)
  if ((await tabs.count()) === 0) return
  const item = tabs.getByRole("tab", { name: tab, exact: true })
  if ((await item.count()) === 0) return
  await waitFor(
    () =>
      within(
        item
          .click({ timeout: LOOK_MS })
          .then(() => item.getAttribute("aria-selected", { timeout: LOOK_MS })),
        null,
      ),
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
  await page
    .getByRole("button", { name: /^(Back to nessa Studio|Close settings)$/ })
    .first()
    .click()
  const panel = page.locator(settingsPanel)
  await waitFor(
    () => panel.count(),
    (count) => count === 0,
    abort,
    "Settings to close",
  )
}
