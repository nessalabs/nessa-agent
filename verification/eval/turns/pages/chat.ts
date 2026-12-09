import type { Locator, Page } from "playwright"
import { waitFor } from "../../src/index.ts"

const STEP_MS = 30_000

export const chat = {
  row: (id: string) => `[data-session-row="${id}"]`,
  dock: ".workspace-conversation .workspace-dock",
  focusedPane: '.workspace-pane[data-focused="true"]',
  paneHome: ".workspace-pane-home",
  modelChip: '[data-slot="model-level-picker-trigger"]',
  modelPicker: '[data-slot="model-level-picker"]',
  modelRail: '[data-slot="model-level-picker-rail-item"]',
  modelSearch: '[data-slot="model-level-picker-search"] input',
  modelOption: '[data-slot="model-level-picker-row"]',
  modelOptionLabel: '[data-slot="model-level-picker-row-label"]',
  handoffLine: '[data-role="handoff"]',
  threadReport: '[data-role="thread-report"]',
  chatPill: (id: string) => `[data-chat-pill="${id}"]`,
}

export async function openChat(page: Page, id: string): Promise<Locator> {
  await page.locator(chat.row(id)).first().click({ timeout: STEP_MS })
  const dock = page.locator(chat.dock)
  await dock.waitFor({ state: "visible", timeout: STEP_MS })
  return dock
}

export async function openModelPicker(page: Page, dock: Locator): Promise<Locator> {
  const chip = dock.locator(chat.modelChip)
  if ((await chip.count()) > 0 && (await chip.first().isVisible())) {
    await chip.first().click({ timeout: STEP_MS })
  } else {
    await dock.getByRole("button", { name: "More" }).click({ timeout: STEP_MS })
    await page.getByRole("menuitem", { name: /^Model/ }).click({ timeout: STEP_MS })
  }
  const picker = page.locator(chat.modelPicker)
  await picker.waitFor({ state: "visible", timeout: STEP_MS })
  return picker
}

export async function pickModel(
  page: Page,
  dock: Locator,
  displayName: string,
): Promise<void> {
  const picker = await openModelPicker(page, dock)
  const search = picker.locator(chat.modelSearch)
  await search.waitFor({ state: "visible", timeout: STEP_MS })
  await search.fill(displayName)
  const option = picker.locator(chat.modelOption).filter({
    has: picker.locator(chat.modelOptionLabel).getByText(displayName, { exact: true }),
  })
  await option.first().waitFor({ state: "visible", timeout: STEP_MS })
  await option.first().locator(chat.modelOptionLabel).click({ timeout: STEP_MS })
  await picker.waitFor({ state: "hidden", timeout: STEP_MS })
}

export async function chooseRowAction(
  page: Page,
  conversationId: string,
  label: string,
  abort: AbortSignal,
): Promise<void> {
  const row = page.locator(chat.row(conversationId)).first()
  const more = row.locator('[data-session-action="more"]')
  await waitFor(
    async () => {
      await row.hover({ timeout: STEP_MS })
      try {
        await more.click({ timeout: 2_000 })
        return true
      } catch {
        return false
      }
    },
    (clicked) => clicked,
    abort,
    `row More button for ${conversationId}`,
  )
  await page
    .getByRole("menuitem", { name: label, exact: true })
    .click({ timeout: STEP_MS })
}
