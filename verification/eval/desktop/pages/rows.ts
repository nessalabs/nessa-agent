import type { Locator, Page } from "playwright"
import { waitFor } from "../../src/index.ts"

const STEP_MS = 15_000

export function chatRow(page: Page, conversationId: string): Locator {
  return page.locator(`[data-session-row="${conversationId}"]`)
}

export function reachRow(
  page: Page,
  conversationId: string,
  title: string,
  abort: AbortSignal,
): Promise<number> {
  const row = chatRow(page, conversationId).filter({ hasText: title })
  return waitFor(
    async () => {
      const drawn = await row.count()
      if (drawn === 0)
        await page.locator(".workspace-list-scroll").evaluateAll(([list]) => {
          if (!list) return
          const isAtEnd = list.scrollHeight - list.scrollTop - list.clientHeight < 2
          list.scrollTop = isAtEnd ? 0 : list.scrollTop + list.clientHeight
        })
      return drawn
    },
    (count) => count > 0,
    abort,
    `the row "${title}" in the list, scrolled to where it is drawn`,
  )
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
