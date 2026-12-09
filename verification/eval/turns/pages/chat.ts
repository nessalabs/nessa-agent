import assert from "node:assert/strict"
import type { Locator, Page } from "playwright"
import { waitFor, type PersonClient } from "../../src/index.ts"

const STEP_MS = 30_000

const ACCESS_ITEMS = {
  ask: "Ask for approval",
  auto: "Auto approval",
  full: "Full access",
} as const

export const ACCESS_VALUES = {
  ask: "ask-approval",
  auto: "auto-approval",
  full: "full-access",
} as const

export type AccessMode = keyof typeof ACCESS_ITEMS

export const chat = {
  row: (id: string) => `[data-session-row="${id}"]`,
  dock: ".workspace-conversation .workspace-dock",
  focusedPane: "[data-pane-key][data-pane-focused]",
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
  approvalCard: ".workspace-approval",
  reviewCard: (review: string) => `.workspace-approval[data-review="${review}"]`,
  needsYou: '[data-list-group="needs-you"]',
  accessShield: '[data-slot="composer-access-mode"]',
  accessMenu: '[data-slot="composer-access-mode-content"]',
  decisionsView: "[data-decisions-view]",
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

export async function findReviewByTitle(
  client: PersonClient,
  conversationId: string,
  expectedTitle: string,
): Promise<string | undefined> {
  const view = await client.conversation.read(conversationId)
  for (const entry of view.permissions ?? []) {
    const detail = await client.conversation
      .permissionReview(conversationId, entry.review)
      .catch(() => undefined)
    if (detail?.title === expectedTitle) return entry.review
  }
  return undefined
}

export async function answerReviewCard(
  client: PersonClient,
  page: Page,
  conversationId: string,
  answer: "allow" | "deny",
  abort: AbortSignal,
  expectedTitle?: string,
): Promise<string> {
  const review = await waitFor(
    async () => {
      if (expectedTitle !== undefined) {
        return findReviewByTitle(client, conversationId, expectedTitle)
      }
      const view = await client.conversation.read(conversationId)
      return view.permissions?.[0]?.review
    },
    (found) => found !== undefined,
    abort,
    `review ${expectedTitle ?? "card"} to open`,
  )
  assert.ok(review, `an open review must exist for ${expectedTitle ?? conversationId}`)

  const card = page.locator(chat.reviewCard(review)).first()
  await card.waitFor({ state: "visible", timeout: STEP_MS })
  const label = answer === "allow" ? "Allow once" : "Deny"
  await card.getByRole("button", { name: label, exact: true }).click({ timeout: STEP_MS })

  await waitFor(
    async () => {
      const view = await client.conversation.read(conversationId)
      return !(view.permissions ?? []).some((each) => each.review === review)
    },
    (cleared) => cleared,
    abort,
    `review ${review} to clear after ${label}`,
  )
  return review
}

export async function pickAccessMode(
  page: Page,
  dock: Locator,
  mode: AccessMode,
  abort: AbortSignal,
): Promise<void> {
  const shield = dock.locator(chat.accessShield)
  await shield.click({ timeout: STEP_MS })
  const menu = page.locator(chat.accessMenu)
  await menu.waitFor({ state: "visible", timeout: STEP_MS })
  await menu
    .getByRole("menuitemradio", { name: ACCESS_ITEMS[mode], exact: true })
    .click({ timeout: STEP_MS })
  await waitFor(
    () => shield.evaluate((node) => node === document.activeElement),
    (focused) => focused,
    abort,
    `focus to return to the access shield after picking ${mode}`,
  )
}

export async function waitForAccessMode(
  client: PersonClient,
  conversationId: string,
  mode: AccessMode,
  abort: AbortSignal,
): Promise<void> {
  await waitFor(
    async () => (await client.conversation.read(conversationId)).approvalMode,
    (current) => current === mode,
    abort,
    `gateway approvalMode to become ${mode}`,
  )
}
