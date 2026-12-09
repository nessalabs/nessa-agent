import assert from "node:assert/strict"
import type { Page } from "playwright"
import { waitFor, type PersonClient } from "../../src/index.ts"
import { STEP_MS } from "../turns.ts"
import { chat } from "./chat.ts"

export const NEW_SESSION_KEY = process.platform === "darwin" ? "Meta+n" : "Control+n"

export const COORDINATOR_JOB = "You are this channel's coordinator."

export type ListedChannel = Awaited<
  ReturnType<PersonClient["channels"]["list"]>
>["channels"][number]

export async function makeChannel(
  page: Page,
  client: PersonClient,
  options: { readonly name: string; readonly coordinator?: boolean },
  abort: AbortSignal,
): Promise<ListedChannel> {
  const coordinator = options.coordinator ?? true
  const head = page.locator(".workspace-sidebar .workspace-section-head").first()
  await head.hover({ timeout: STEP_MS })
  await head.locator(".workspace-section-add").click({ timeout: STEP_MS })
  const flow = page.locator(".new-channel")
  await flow
    .locator('.new-channel-asked[data-step="name"]')
    .waitFor({ state: "visible", timeout: STEP_MS })
  await flow.locator('.new-channel-field[data-step="name"]').fill(options.name)
  await page.keyboard.press("Enter")

  const currentStep = () =>
    flow
      .locator(".new-channel-asked[data-step]")
      .first()
      .getAttribute("data-step")
      .catch(() => null)

  let step = await waitFor(
    currentStep,
    (next) => next !== null && next !== "name",
    abort,
    "the new channel flow to advance past name",
  )
  if (step === "owner") {
    await flow.getByRole("radio", { name: /^Just you/ }).click({ timeout: STEP_MS })
    step = await waitFor(
      currentStep,
      (next) => next !== null && next !== "owner",
      abort,
      "the new channel flow to advance past owner",
    )
  }
  if (step === "folder") {
    await flow
      .getByRole("button", { name: "Make one for me" })
      .click({ timeout: STEP_MS })
    step = await waitFor(
      currentStep,
      (next) => next !== null && next !== "folder",
      abort,
      "the new channel flow to advance past folder",
    )
  }

  assert.equal(step, "coordinator")
  const coordinatorChoice = flow.locator("[data-new-channel-coordinator]")
  assert.equal(await coordinatorChoice.inputValue(), "on")
  if (!coordinator) await coordinatorChoice.selectOption("off")
  await flow.locator(".new-channel-placement").focus()
  await page.keyboard.press("Enter")

  step = await waitFor(
    currentStep,
    (next) => next !== null && next !== "coordinator",
    abort,
    "the new channel flow to advance past coordinator",
  )
  if (step === "issues") {
    await flow.locator(".new-channel-placement:has([data-new-channel-issues])").focus()
    await page.keyboard.press("Enter")
    step = await waitFor(
      currentStep,
      (next) => next !== null && next !== "issues",
      abort,
      "the new channel flow to advance past issues",
    )
  }

  assert.equal(step, "model")
  await page.keyboard.press("Enter")

  await flow
    .locator('.new-channel-asked[data-step="notes"]')
    .waitFor({ state: "visible", timeout: STEP_MS })
  await page.keyboard.press("Enter")

  await waitFor(
    async () =>
      (await flow.locator('.new-channel-asked[data-step="notes"]').count()) === 0,
    (done) => done,
    abort,
    "the new channel flow to advance past notes",
  )
  await flow.getByRole("button", { name: /^Create channel/ }).click({ timeout: STEP_MS })
  await flow.waitFor({ state: "detached", timeout: STEP_MS })

  const { channels } = await client.channels.list()
  const listed = channels.find((channel) => channel.name === options.name)
  assert.ok(listed !== undefined, `the gateway did not list channel ${options.name}`)
  assert.equal(listed.coordinatorOn, coordinator)
  assert.ok(listed.coordinatorConversationId !== undefined)
  return listed
}

export async function switchCoordinator(
  page: Page,
  client: PersonClient,
  channel: ListedChannel & { readonly windowId?: string },
  on: boolean,
  abort: AbortSignal,
): Promise<ListedChannel> {
  const dialog = page.locator("[data-channel-settings]")
  const shown = channel.windowId ?? channel.channelId
  try {
    await page
      .locator(".workspace-sidebar nav")
      .getByText(channel.name, { exact: true })
      .first()
      .hover({ timeout: STEP_MS })
    await page
      .locator(`[data-channel-settings-open="${shown}"]`)
      .click({ timeout: STEP_MS })
    const control = dialog.locator(`[data-channel-coordinator="${shown}"]`)
    await control
      .locator("[data-choice-trigger]:enabled")
      .waitFor({ state: "visible", timeout: STEP_MS })
    await control.locator("[data-choice-trigger]").click({ timeout: STEP_MS })
    await page
      .locator(`[role="menuitemradio"][data-value="${on ? "on" : "off"}"]`)
      .click({ timeout: STEP_MS })
    await page.locator('[role="menu"]').waitFor({ state: "hidden", timeout: STEP_MS })
    await waitFor(
      async () => (await control.getAttribute("data-coordinator-on")) === String(on),
      (matched) => matched,
      abort,
      `channel settings to show coordinator ${on ? "on" : "off"}`,
    )
  } finally {
    for (let tries = 0; tries < 3 && (await dialog.count()) > 0; tries += 1) {
      await page.keyboard.press("Escape")
      await dialog.waitFor({ state: "detached", timeout: 2_000 }).catch(() => {})
    }
  }
  const updated = await waitFor(
    async () => {
      const { channels } = await client.channels.list()
      const listed = channels.find((each) => each.channelId === channel.channelId)
      return listed?.coordinatorOn === on ? listed : undefined
    },
    (found) => found !== undefined,
    abort,
    `gateway to list coordinator ${on ? "on" : "off"}`,
  )
  assert.ok(updated !== undefined)
  assert.equal(updated.coordinatorConversationId, channel.coordinatorConversationId)
  return updated
}

export async function assertCoordinatorPinned(
  page: Page,
  channel: ListedChannel,
  pinned: boolean,
  abort: AbortSignal,
): Promise<void> {
  await page
    .locator(".workspace-sidebar nav")
    .getByText(channel.name, { exact: true })
    .first()
    .click({ timeout: STEP_MS })
  await waitFor(
    async () => {
      const row = page.locator("[data-list-group] [data-session-row]").first()
      if ((await row.count()) === 0) return false
      const id = await row.getAttribute("data-session-row")
      const group = await row.evaluate((node) =>
        node.closest("[data-list-group]")?.getAttribute("data-list-group"),
      )
      const isTopCoordinator =
        id === channel.coordinatorConversationId && group === "coordinator"
      return isTopCoordinator === pinned
    },
    (matched) => matched,
    abort,
    pinned
      ? "the coordinator to be pinned first in its own group"
      : "the coordinator to stop being pinned while off",
  )
}

export async function sendFromHome(
  page: Page,
  client: PersonClient,
  text: string,
  abort: AbortSignal,
): Promise<string> {
  const beforeIds = new Set(
    (await client.conversation.list({})).conversations.map((each) => each.conversationId),
  )
  const selectedBefore = page.locator('[data-session-row][aria-selected="true"]').first()
  const previousSelected =
    (await selectedBefore.count()) > 0
      ? await selectedBefore.getAttribute("data-session-row")
      : null
  const home = page.locator(`${chat.focusedPane} ${chat.paneHome}`)
  const field = home.getByRole("textbox", { name: "Message" })
  await field.waitFor({ state: "visible", timeout: STEP_MS })
  await field.fill(text)
  await home.getByRole("button", { name: "Send" }).click({ timeout: STEP_MS })
  const conversationId = await waitFor(
    async () => {
      const selected = page.locator('[data-session-row][aria-selected="true"]').first()
      if ((await selected.count()) === 0) return undefined
      const id = await selected.getAttribute("data-session-row")
      if (!id || id === previousSelected || beforeIds.has(id)) return undefined
      return id
    },
    (id) => id !== undefined,
    abort,
    "the new conversation from Home to be listed and selected",
  )
  assert.ok(conversationId !== undefined)
  return conversationId
}
