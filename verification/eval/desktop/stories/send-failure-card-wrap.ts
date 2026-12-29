import assert from "node:assert/strict"
import type { WebSocketRoute } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"
import { createChatInWindow } from "../pages/workspace.ts"
import { assertBeside, assertUnder, narrow, readWrap } from "../pages/wrap.ts"
import { commandKey } from "../../src/command-key.ts"

const CARD = ".agents-overview-peek [data-send-failure]"
const TEXT = "[data-send-failure] > span:first-child"
const ACTIONS = "[data-send-failure] > span:nth-of-type(2)"

function refusesSubmit(socket: WebSocketRoute): void {
  const server = socket.connectToServer()
  socket.onMessage((message) => {
    const frame: unknown = typeof message === "string" ? JSON.parse(message) : undefined
    if (
      typeof frame === "object" &&
      frame !== null &&
      ["conversation.submit", "sessions.send"].includes(
        String((frame as { method?: unknown }).method),
      )
    ) {
      socket.send(
        JSON.stringify({
          type: "res",
          id: (frame as { id?: unknown }).id,
          ok: false,
          error: {
            code: "invalid_request",
            message: "simulated send refusal",
            applied: "no",
          },
        }),
      )
      return
    }
    server.send(message)
  })
}

export default story(
  {
    rule: "SENDFAIL-002",
    scenario: "overview-card-actions-wrap-full-width",
    needs: ["world.local", "world.window.chromium", "world.window.webkit", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    for (const engine of ["chromium", "webkit"] as const) {
      const windowHandle = await people.owner.window(engine)
      const { page } = windowHandle
      try {
        await page.setViewportSize({ width: 1440, height: 900 })
        const chatId = await createChatInWindow(
          page,
          client,
          agent,
          `${engine} overview seed prompt`,
          `${engine} overview seed reply`,
          abort,
        )
        await page
          .context()
          .routeWebSocket(/\/(?:browser\/session|connection)(?:\?|$)/, refusesSubmit)
        await page.reload()
        await chatRow(page, chatId).first().waitFor({ timeout: 30_000 })
        await page.keyboard.press(`${await commandKey(page)}+Shift+KeyA`)
        await page.locator("[data-overview-listed]").waitFor({ timeout: 30_000 })
        const item = page.locator(`[data-overview-item="${chatId}"]`).first()
        if ((await item.count()) === 0)
          await page.getByRole("button", { name: "Show all" }).click()
        await item.waitFor({ timeout: 30_000 })
        await item.click()
        const field = page.locator(
          `.agents-overview-peek [data-reply-for="${chatId}"] textarea`,
        )
        await field.waitFor({ timeout: 30_000 })
        await field.fill(`${engine} reply that is refused`)
        await field.press("Enter")
        const card = page.locator(CARD)
        await waitFor(
          () => card.count(),
          (count) => count === 1,
          abort,
          `${engine}: the send failure card to show above the reply pill`,
        )
        assert.ok(
          (await card.innerText()).includes("Send again"),
          "the card offers Send again",
        )
        const wide = await readWrap(card, TEXT, ACTIONS)
        assertBeside(wide, `${engine} wide send failure card`)
        await narrow(card, 240)
        assertUnder(await readWrap(card, TEXT, ACTIONS), `${engine} 240px card`)
        assert.deepEqual(
          windowHandle
            .errors()
            .filter((error) => !error.includes("simulated send refusal")),
          [],
        )
      } finally {
        await windowHandle.close()
      }
    }
  },
)
