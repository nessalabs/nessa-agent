import assert from "node:assert/strict"
import type { Page } from "playwright"
import { waitFor, type PersonClient } from "../../src/index.ts"
import { STEP_MS } from "../turns.ts"
import { createNewProject } from "../../desktop/pages/new-project.ts"
import { chat } from "./chat.ts"
import { everyProject } from "../../src/client-steps.ts"

export const NEW_SESSION_KEY = process.platform === "darwin" ? "Meta+n" : "Control+n"

export const COORDINATOR_JOB = "You are this channel's coordinator."
export const COORDINATOR_RULES = [
  "This chat shows the person only what you post with post_message.",
  "answer yourself, and start no thread to find the answer",
  "look first: list_threads shows this project's threads",
  "continue that thread with send_message",
]

export type ListedChannel = Awaited<
  ReturnType<PersonClient["projects"]["list"]>
>["items"][number]

export async function makeChannel(
  page: Page,
  client: PersonClient,
  options: { readonly name: string; readonly coordinator?: boolean },
  abort: AbortSignal,
): Promise<ListedChannel> {
  const coordinator = options.coordinator ?? true
  await createNewProject(page, { name: options.name }, STEP_MS)
  const { channels } = await everyProject(client)
  const made = channels.find((channel) => channel.name === options.name)
  assert.ok(made !== undefined, `the gateway did not list channel ${options.name}`)
  assert.equal(made.coordinatorOn, true, "every new project starts with its coordinator")
  assert.ok(made.coordinatorSessionId !== undefined)
  return coordinator ? made : switchCoordinator(client, made, false, abort)
}

export async function switchCoordinator(
  client: PersonClient,
  channel: ListedChannel,
  on: boolean,
  abort: AbortSignal,
): Promise<ListedChannel> {
  await client.projects.setCoordinator({ projectId: channel.projectId, on })
  const updated = await waitFor(
    async () => {
      const { channels } = await everyProject(client)
      const listed = channels.find((each) => each.projectId === channel.projectId)
      return listed?.coordinatorOn === on ? listed : undefined
    },
    (found) => found !== undefined,
    abort,
    `gateway to list coordinator ${on ? "on" : "off"}`,
  )
  assert.ok(updated !== undefined)
  assert.equal(updated.coordinatorSessionId, channel.coordinatorSessionId)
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
        id === channel.coordinatorSessionId && group === "coordinator"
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
    (await client.sessions.list()).items.map((each) => each.sessionId),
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
