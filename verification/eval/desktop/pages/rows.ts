import type { Locator, Page } from "playwright"
import { waitFor } from "../../src/index.ts"

const STEP_MS = 15_000

export function chatRow(page: Page, conversationId: string): Locator {
  return page.locator(`[data-session-row="${conversationId}"]`)
}

export async function chooseOnRow(
  page: Page,
  conversationId: string,
  label: string,
  abort: AbortSignal,
): Promise<void> {
  const row = chatRow(page, conversationId).first()
  const more = row.locator('[data-session-action="more"]')
  await waitFor(
    async () => {
      await row.hover({ timeout: STEP_MS })
      return more.click({ timeout: 2_000 }).then(
        () => true,
        () => false,
      )
    },
    (clicked) => clicked,
    abort,
    `the More button on ${conversationId}'s row`,
  )
  await page
    .getByRole("menuitem", { name: label, exact: true })
    .click({ timeout: STEP_MS })
}

export async function rowCount(page: Page, conversationId: string): Promise<number> {
  return chatRow(page, conversationId).count()
}

export async function rowTitled(
  page: Page,
  conversationId: string,
  title: string,
): Promise<number> {
  return chatRow(page, conversationId)
    .filter({ has: page.getByText(title, { exact: true }) })
    .count()
}

export async function sendInChat(
  page: Page,
  conversationId: string,
  text: string,
): Promise<void> {
  await chatRow(page, conversationId).first().click({ timeout: STEP_MS })
  const dock = page.locator(".workspace-conversation .workspace-dock")
  await dock.waitFor({ state: "visible", timeout: STEP_MS })
  const box = dock.locator("[data-composer-field]")
  await box.fill(text)
  await dock
    .getByRole("button", { name: "Send", exact: true })
    .click({ timeout: STEP_MS })
}
