import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chat, openChat, pickModel } from "../pages/chat.ts"
import {
  completedSelection,
  queueModelReply,
  seedSelection,
} from "../pages/model-selection.ts"
import { sendText } from "../../src/client-steps.ts"

export default story(
  {
    rule: "MODEL-080",
    scenario: "send-while-turn-runs-waits",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async (context) => {
    const selection = await seedSelection(context, "codex", "codex")
    const {
      client,
      sessionId: conversationId,
      current,
      target,
      source,
      abort,
    } = selection
    const window = await context.people.owner.window("chromium")
    const { page } = window
    try {
      const dock = await openChat(page, conversationId)
      const pane = page.locator(chat.focusedPane)
      const working = "Working on the original model"
      await source.queueTurn({
        steps: [{ do: "text", chunks: [working] }, { do: "wait-cancel" }],
      })
      await sendText(client, conversationId, "Keep working until stopped")
      await waitFor(
        () => pane.getByText(working, { exact: true }).isVisible(),
        Boolean,
        abort,
        "the running turn",
      )
      await pickModel(page, dock, target.displayName)
      const prompt = "Use the new model when idle"
      const field = dock.getByRole("textbox", { name: "Message" })
      await field.fill(prompt)
      await field.press("Enter")
      const waiting = pane.locator("[data-waiting-model]")
      await waitFor(() => waiting.isVisible(), Boolean, abort, "the waiting message")
      assert.ok((await waiting.innerText()).includes("Waiting for this turn to finish"))
      const held = await client.sessions.get({ sessionId: conversationId })
      assert.equal(held.model, current.modelId)
      assert.equal(held.modelChange, undefined)
      assert.equal(held.pending.length, 0)
      assert.equal(held.messages.length, 2)
      const running = held.messages[1]
      assert.equal(running.status, "running")
      await queueModelReply(source)
      await dock.getByRole("button", { name: "Stop", exact: true }).click()
      const seen = new Set(held.messages.map((message) => message.turnId))
      const view = await completedSelection(selection, page, prompt, seen)
      assert.equal(
        view.messages.find((message) => message.turnId === running.turnId)?.status,
        "cancelled",
      )
      assert.equal(view.messages.length, 3)
      assert.equal(await waiting.count(), 0)
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
