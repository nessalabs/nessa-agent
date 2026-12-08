import type { Locator, Page } from "playwright"

const STEP_MS = 30_000

export const chat = {
  row: (id: string) => `[data-session-row="${id}"]`,
  dock: ".workspace-conversation .workspace-dock",
  modelPicker: '[data-slot="model-level-picker"]',
  modelRail: '[data-slot="model-level-picker-rail-item"]',
}

export async function openChat(page: Page, id: string): Promise<Locator> {
  await page.locator(chat.row(id)).first().click({ timeout: STEP_MS })
  const dock = page.locator(chat.dock)
  await dock.waitFor({ state: "visible", timeout: STEP_MS })
  return dock
}

export async function openModelPicker(page: Page, dock: Locator): Promise<Locator> {
  await dock.getByRole("button", { name: "More" }).click({ timeout: STEP_MS })
  await page.getByRole("menuitem", { name: /^Model/ }).click({ timeout: STEP_MS })
  const picker = page.locator(chat.modelPicker)
  await picker.waitFor({ state: "visible", timeout: STEP_MS })
  return picker
}
