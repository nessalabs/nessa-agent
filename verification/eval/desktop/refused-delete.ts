import assert from "node:assert/strict"
import type { Page } from "playwright"
import type { CheckContext } from "../src/api.ts"
import { waitFor } from "../src/index.ts"
import { chatRow } from "./pages/rows.ts"
import { createChatInWindow } from "./pages/workspace.ts"

const STEP_MS = 15_000
const CONNECTION = /\/(?:browser\/session|connection)(?:\?|$)/

async function refuseFirst(page: Page, method: string): Promise<() => number> {
  let refused = 0
  await page.context().routeWebSocket(CONNECTION, (socket) => {
    const server = socket.connectToServer()
    socket.onMessage((message) => {
      const request = typeof message === "string" ? requestIn(message) : undefined
      if (refused > 0 || request?.method !== method) return server.send(message)
      refused += 1
      socket.send(
        JSON.stringify({
          type: "res",
          id: request.id,
          ok: false,
          error: { code: "invalid_request", message: "no delete today", applied: "no" },
        }),
      )
    })
  })
  return () => refused
}

function requestIn(text: string): { id?: unknown; method?: unknown } | undefined {
  try {
    const frame: unknown = JSON.parse(text)
    return typeof frame === "object" && frame !== null ? frame : undefined
  } catch {
    return undefined
  }
}

export async function refusedDeleteSaysSo(
  { world, people, abort }: CheckContext,
  browser: "chromium" | "webkit",
): Promise<void> {
  const client = await people.owner.app()
  const window = await people.owner.window(browser)
  const { page } = window
  const chatId = await createChatInWindow(
    page,
    client,
    world.agent("codex"),
    "a chat to delete",
    "ready to be deleted",
    abort,
  )
  const refusals = await refuseFirst(page, "sessions.delete")
  await page.reload()
  const row = chatRow(page, chatId).first()
  await row.waitFor({ timeout: STEP_MS })

  const askDelete = async () => {
    await row.hover()
    await row.locator('[data-session-action="more"]').click()
    await page.getByRole("menuitem", { name: "Delete…" }).click()
    await page
      .locator("[data-delete-session]")
      .getByRole("button", { name: "Delete", exact: true })
      .click()
  }

  await askDelete()
  const notice = page.locator("[data-toast]")
  await notice
    .filter({ hasText: "Couldn’t delete the chat" })
    .waitFor({ timeout: STEP_MS })
  assert.equal(refusals(), 1, "the first delete was refused")
  assert.equal(await row.count(), 1, "the chat is still in the list")
  assert.ok(
    !(await notice.innerText()).includes("no delete today"),
    "the card says it in the window's words",
  )
  await notice.hover()

  await askDelete()
  await waitFor(
    () => row.count(),
    (count) => count === 0,
    abort,
    "the second delete to take the chat out of the list",
  )
  await notice.waitFor({ state: "detached", timeout: STEP_MS })
}
