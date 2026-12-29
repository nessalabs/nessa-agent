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
  switchingModel: "[data-switching-model]",
  pendingModelSwitch: "[data-pending-model-switch]",
  handoffLine: '[data-role="handoff"]',
  threadReport: '[data-role="thread-report"]',
  chatLink: (id: string) => `[data-chat-link="${id}"]`,
  chatPill: (id: string) => `[data-chat-pill="${id}"]`,
  approvalCard: ".workspace-approval",
  reviewCard: (review: string) =>
    `:is(.workspace-approval, .publish-ask)[data-review="${review}"]`,
  needsYou: '[data-list-group="needs-you"]',
  accessShield: '[data-slot="composer-access-mode"]',
  accessMenu: '[data-slot="composer-access-mode-content"]',
  decisionsView: "[data-decisions-view]",
  composerSaid:
    ".desktop-composer > :not(.desktop-composer-body, .desktop-composer-row, .desktop-composer-wake), .desktop-composer [role=status], .desktop-composer [role=alert], .desktop-composer [aria-live]",
  pickerNote: '.desktop-tip-anchor:has(> [data-slot="model-level-picker-trigger"])',
}

export const SIGN_IN_REQUIRED_NOTE = "isn’t signed in where this chat runs"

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
    has: page.locator(chat.modelOptionLabel).getByText(displayName, { exact: true }),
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
  const view = await client.sessions.get({ sessionId: conversationId })
  for (const entry of view.permissions ?? []) {
    const detail = await client.chat
      .readReview({ sessionId: conversationId, reviewId: entry.reviewId })
      .catch(() => undefined)
    if (detail?.title === expectedTitle) return entry.reviewId
  }
  return undefined
}

const toolAnswers = { allow: "Allow once", deny: "Deny" } as const
const publishAnswers = { allow: /^(Publish|Update)$/, deny: "Not now" } as const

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
      const view = await client.sessions.get({ sessionId: conversationId })
      return view.permissions?.[0]?.reviewId
    },
    (found) => found !== undefined,
    abort,
    `review ${expectedTitle ?? "card"} to open`,
  )
  assert.ok(review, `an open review must exist for ${expectedTitle ?? conversationId}`)

  const card = page.locator(chat.reviewCard(review)).first()
  await card.waitFor({ state: "visible", timeout: STEP_MS })
  const isPublishAsk = (await card.getAttribute("data-publish-ask")) !== null
  const label = isPublishAsk ? publishAnswers[answer] : toolAnswers[answer]
  await card.getByRole("button", { name: label, exact: true }).click({ timeout: STEP_MS })

  await waitFor(
    async () => {
      const view = await client.sessions.get({ sessionId: conversationId })
      return !(view.permissions ?? []).some((each) => each.reviewId === review)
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
    async () => (await client.sessions.get({ sessionId: conversationId })).approvalMode,
    (current) => current === mode,
    abort,
    `gateway approvalMode to become ${mode}`,
  )
}

export async function assertComposerSaysNothing(
  dock: Locator,
  when: string,
): Promise<void> {
  const said = await dock
    .locator(chat.composerSaid)
    .evaluateAll((nodes) => nodes.map((node) => node.outerHTML.slice(0, 160)))
    .catch(() => [])
  assert.deepEqual(said, [], `composer must say nothing ${when}`)
}

export type HostNotice = {
  readonly conversationId: string
  readonly executionId: string
  readonly permissionId: string
  readonly title: string
  readonly body: string
}

export type HostNoticeState = {
  readonly up: readonly HostNotice[]
  readonly posted: readonly HostNotice[]
  readonly withdrawn: readonly HostNotice[]
  readonly syncs: number
}

export async function hostNotices(page: Page): Promise<HostNoticeState | null> {
  return page
    .evaluate(() => {
      const state = (window as unknown as { __fakeHostNotices?: HostNoticeState })
        .__fakeHostNotices
      return state
        ? {
            up: [...state.up],
            posted: [...state.posted],
            withdrawn: [...state.withdrawn],
            syncs: state.syncs,
          }
        : null
    })
    .catch(() => null)
}

export function sameNotice(a: HostNotice, b: HostNotice): boolean {
  return (
    a.conversationId === b.conversationId &&
    a.executionId === b.executionId &&
    a.permissionId === b.permissionId
  )
}

export async function openHostNotice(
  page: Page,
  conversationId: string,
): Promise<number> {
  return page.evaluate(
    (id) =>
      (
        window as unknown as {
          __fakeHostOpenNotice?: (conversationId: string) => number
        }
      ).__fakeHostOpenNotice?.(id) ?? 0,
    conversationId,
  )
}

export async function waitForNoticeTakenBack(
  page: Page,
  notice: HostNotice,
  abort: AbortSignal,
  what: string,
): Promise<void> {
  await waitFor(
    async () => {
      const notices = await hostNotices(page)
      return (
        notices !== null &&
        !notices.up.some((each) => sameNotice(each, notice)) &&
        notices.withdrawn.some((each) => sameNotice(each, notice))
      )
    },
    (gone) => gone,
    abort,
    what,
  )
}

export async function cardFitsPane(
  card: Locator,
  what: string,
  abort: AbortSignal,
): Promise<void> {
  await waitFor(
    () =>
      card.evaluate((element, focusedPane) => {
        const box = element.getBoundingClientRect()
        const room = element.closest(focusedPane)?.getBoundingClientRect()
        return {
          card: [box.left, box.right],
          pane: room ? [room.left, room.right] : null,
        }
      }, chat.focusedPane),
    ({ card: [left = 0, right = 0], pane }) => {
      const [from, to] = pane ?? []
      return (
        from !== undefined &&
        to !== undefined &&
        right > left &&
        left >= from - 1 &&
        right <= to + 1
      )
    },
    AbortSignal.any([abort, AbortSignal.timeout(STEP_MS)]),
    `${what} to fit inside its pane`,
  )
}
