import assert from "node:assert/strict"
import type { Page } from "playwright"
import { waitFor } from "../../src/index.ts"
import { chat } from "./chat.ts"

export async function loseFirstSwitchAnswer(
  page: Page,
  conversationId: string,
  abort: AbortSignal,
) {
  const attempts: string[] = []
  const answers: unknown[] = []
  let reconnected = false
  await page.routeWebSocket(/\/(?:browser\/session|connection)(?:\?|$)/, (socket) => {
    const server = socket.connectToServer()
    const pending = new Set<string>()
    const reconnect = answers.length > 0
    socket.onMessage((raw) => {
      const frame = JSON.parse(String(raw))
      if (
        frame.method === "sessions.setAgent" &&
        frame.params.sessionId === conversationId
      ) {
        pending.add(frame.id)
        attempts.push(frame.params.requestId)
      }
      server.send(raw)
    })
    server.onMessage(async (raw) => {
      const frame = JSON.parse(String(raw))
      if (
        reconnect &&
        frame.event === "follows.changed" &&
        frame.payload.change?.view?.sessionId === conversationId
      )
        reconnected = true
      if (frame.type === "res" && pending.delete(frame.id)) {
        answers.push(frame.ok ? frame.payload : frame.error.code)
        if (answers.length === 1) {
          await socket.close({ code: 1011, reason: "lost switch answer" })
          return
        }
      }
      socket.send(raw)
    })
  })
  await page.reload({ waitUntil: "domcontentloaded" })
  const row = page.locator(chat.focusedPane).locator(".workspace-unsent[data-unsent]")
  return {
    row,
    async lost() {
      await waitFor(
        () => row.isVisible(),
        Boolean,
        abort,
        "an unsent message after losing the switch answer",
      )
      assert.ok(attempts[0])
      assert.equal(attempts.length, 1)
      assert.equal(answers.length, 1)
      await waitFor(
        () => reconnected,
        Boolean,
        abort,
        "the chat subscription to reconnect",
      )
      return { requestId: attempts[0], answer: answers[0] }
    },
    async retry() {
      await row.locator("[data-unsent-retry]").click()
      await waitFor(
        () => answers.length,
        (count) => count >= 2,
        abort,
        "the replayed switch answer",
      )
      assert.deepEqual(attempts, [attempts[0], attempts[0]])
      assert.deepEqual(answers, [answers[0], answers[0]])
    },
  }
}
