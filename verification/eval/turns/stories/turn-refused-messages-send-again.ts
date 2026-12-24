import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chat, openChat } from "../pages/chat.ts"
import {
  STEP_MS,
  replyText,
  seedConversation,
  sendFromDock,
  waitForTurn,
} from "../turns.ts"

const TINY_PNG = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=",
  "base64",
)

export default story(
  {
    rule: "TURN-012",
    scenario: "refused-messages-send-again",
    needs: ["world.local", "agent.mock", "agent.mock.claude", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const claude = world.agent("claude")
    const { conversationId } = await seedConversation(
      client,
      (turn) => claude.queueTurn(turn),
      "claude",
      "seed refused messages conversation",
      abort,
    )

    const window = await people.owner.window("chromium")
    try {
      let refuseCount = 0
      await window.page.routeWebSocket(
        /\/(?:browser\/session|connection)(?:\?|$)/,
        (ws) => {
          const server = ws.connectToServer()
          ws.onMessage((raw) => {
            if (typeof raw === "string" && refuseCount > 0) {
              try {
                const frame = JSON.parse(raw) as { id?: string; method?: string }
                if (frame.method === "sessions.send" && frame.id) {
                  refuseCount -= 1
                  ws.send(
                    JSON.stringify({
                      type: "res",
                      id: frame.id,
                      ok: false,
                      error: { code: "unavailable", message: "offline" },
                    }),
                  )
                  return
                }
              } catch {
                server.send(raw)
                return
              }
            }
            server.send(raw)
          })
          server.onMessage((raw) => ws.send(raw))
        },
      )

      await window.page.reload({ waitUntil: "domcontentloaded" })
      await waitFor(
        async () => (await window.page.locator("[data-workspace]").count()) > 0,
        (ready) => ready,
        abort,
        "workspace to reconnect through WebSocket interceptor",
      )

      const dock = await openChat(window.page, conversationId)
      const pane = window.page.locator(chat.focusedPane)
      const unsentRows = pane.locator(".workspace-unsent[data-unsent]")

      refuseCount = 2
      const field = dock.locator('textarea[aria-label="Message"]')
      const sendButton = dock.getByRole("button", { name: "Send", exact: true })

      await field.fill("first")
      await sendButton.click({ timeout: STEP_MS })
      await waitFor(
        async () => await unsentRows.count(),
        (count) => count === 1,
        abort,
        "first refused message to render an unsent row",
      )

      await field.fill("second")
      await sendButton.click({ timeout: STEP_MS })
      await waitFor(
        async () => await unsentRows.count(),
        (count) => count === 2,
        abort,
        "second refused message to render a second unsent row",
      )

      const seenBeforeRetry = new Set(
        (await client.sessions.get({ sessionId: conversationId })).messages.map(
          (each) => each.turnId,
        ),
      )
      await claude.queueTurn({
        steps: [{ do: "text", chunks: ["Answered second."] }, { do: "end" }],
      })
      await unsentRows.nth(1).locator("[data-unsent-retry]").click({ timeout: STEP_MS })

      const { turn: secondTurn } = await waitForTurn(
        client,
        conversationId,
        seenBeforeRetry,
        "second",
        abort,
        "newer refused message to complete after Send again",
      )
      assert.equal(secondTurn.status, "completed")
      assert.ok(replyText(secondTurn).includes("Answered second."))

      await waitFor(
        async () => await unsentRows.count(),
        (count) => count === 1,
        abort,
        "older refused message to remain after newer was sent again",
      )
      const olderRetry = unsentRows.first().locator("[data-unsent-retry]")
      assert.equal(await olderRetry.isDisabled(), false)

      const seenBeforeOlderRetry = new Set(
        (await client.sessions.get({ sessionId: conversationId })).messages.map(
          (each) => each.turnId,
        ),
      )
      await claude.queueTurn({
        steps: [{ do: "text", chunks: ["Answered first."] }, { do: "end" }],
      })
      await olderRetry.click({ timeout: STEP_MS })

      const { turn: firstTurn } = await waitForTurn(
        client,
        conversationId,
        seenBeforeOlderRetry,
        "first",
        abort,
        "older refused message to complete after Send again",
      )
      assert.equal(firstTurn.status, "completed")
      assert.ok(replyText(firstTurn).includes("Answered first."))

      await waitFor(
        async () => await unsentRows.count(),
        (count) => count === 0,
        abort,
        "no unsent rows to remain after both refusals are resent",
      )

      const fileInput = dock.locator('input[type="file"]').first()
      assert.equal(await fileInput.count(), 1)
      refuseCount = 1
      await fileInput.setInputFiles({
        name: "refused.png",
        mimeType: "image/png",
        buffer: TINY_PNG,
      })
      const imageTile = dock.locator(
        '.desktop-composer-image[data-kind="image"] img[alt="refused.png"]',
      )
      await waitFor(
        async () => await imageTile.count(),
        (count) => count === 1,
        abort,
        "image attachment tile to stage in composer",
      )
      const imagePrompt = "first with image"
      await sendFromDock(client, conversationId, dock, imagePrompt)
      await waitFor(
        async () => await unsentRows.count(),
        (count) => count === 1,
        abort,
        "refused image message to render an unsent row",
      )
      const seenBeforeImageRetry = new Set(
        (await client.sessions.get({ sessionId: conversationId })).messages.map(
          (each) => each.turnId,
        ),
      )
      await claude.queueTurn({
        steps: [
          { do: "text", chunks: ["Image resent: ", "${prompt.images}"] },
          { do: "end" },
        ],
      })
      await unsentRows.first().locator("[data-unsent-retry]").click({ timeout: STEP_MS })
      const { turn: imageTurn } = await waitForTurn(
        client,
        conversationId,
        seenBeforeImageRetry,
        imagePrompt,
        abort,
        "refused image message to complete after Send again",
      )
      assert.equal(imageTurn.status, "completed")
      assert.equal(imageTurn.attachments.length, 1)
      assert.ok(replyText(imageTurn).includes(`image/png ${TINY_PNG.length} bytes`))

      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
