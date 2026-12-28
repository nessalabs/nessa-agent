import assert from "node:assert/strict"
import type { Page, WebSocketRoute } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"

const STEP_MS = 15_000
const WORDS = "Hey"

async function refuseFirstCreate(page: Page): Promise<() => number> {
  let refused = 0
  await page
    .context()
    .routeWebSocket(
      /\/(?:browser\/session|connection)(?:\?|$)/,
      (socket: WebSocketRoute) => {
        const server = socket.connectToServer()
        socket.onMessage((message) => {
          const frame: unknown =
            typeof message === "string" ? safeParse(message) : undefined
          if (refused === 0 && isRequest(frame) && frame.method === "sessions.create") {
            refused += 1
            socket.send(
              JSON.stringify({
                type: "res",
                id: frame.id,
                ok: false,
                error: { code: "model_account_missing", message: "no model key" },
              }),
            )
            return
          }
          server.send(message)
        })
      },
    )
  return () => refused
}

function safeParse(text: string): unknown {
  try {
    return JSON.parse(text)
  } catch {
    return undefined
  }
}

function isRequest(frame: unknown): frame is { id: string; method: string } {
  return (
    typeof frame === "object" &&
    frame !== null &&
    typeof (frame as { id?: unknown }).id === "string" &&
    typeof (frame as { method?: unknown }).method === "string"
  )
}

export default story(
  {
    rule: "NEWCHAT-001",
    scenario: "refused-first-message-dismissed",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const window = await people.owner.window("chromium")
    const { page } = window
    const refusals = await refuseFirstCreate(page)
    await page.reload()
    const home = page.locator(".workspace-pane-home")
    await home.waitFor({ state: "visible", timeout: STEP_MS })
    const field = home.locator("[data-composer-field]")
    await field.fill(WORDS)
    await field.press("Enter")
    const dismiss = page.locator("[data-unsent-dismiss]")
    await dismiss.waitFor({ state: "visible", timeout: STEP_MS })
    assert.equal(refusals(), 1, "the window's first create was refused")
    await dismiss.click({ timeout: STEP_MS })
    await waitFor(
      () => page.locator(".workspace-conversation").count(),
      (shown) => shown === 0,
      abort,
      "the chat that never began to leave the pane",
    )
    await home.waitFor({ state: "visible", timeout: STEP_MS })
    assert.equal(
      await page.locator("form.desktop-composer").count(),
      1,
      "the pane holds one composer, the home's",
    )
    assert.equal(
      await page.locator("[data-unsent]").count(),
      0,
      "the refused message is gone with the chat",
    )
    assert.deepEqual(
      window.errors().filter((error) => !error.includes("model_account_missing")),
      [],
    )
  },
)
