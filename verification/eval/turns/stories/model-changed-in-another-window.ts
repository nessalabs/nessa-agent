import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chat, openChat } from "../pages/chat.ts"
import {
  completedSelection,
  queueModelReply,
  seedSelection,
  sendSelection,
} from "../pages/model-selection.ts"
import { sendFromDock } from "../turns.ts"

export default story(
  {
    rule: "MODEL-080",
    scenario: "retry-selection-changed-retargets",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async (context) => {
    const selection = await seedSelection(context, "codex", "codex")
    const { client, sessionId: conversationId, current, source, abort } = selection
    const first = await context.people.owner.window("chromium")
    const { page } = first
    try {
      let release: (() => void) | undefined
      const sends: unknown[] = []
      await page.routeWebSocket(/\/(?:browser\/session|connection)(?:\?|$)/, (socket) => {
        const server = socket.connectToServer()
        socket.onMessage((raw) => {
          const frame = JSON.parse(String(raw))
          if (
            frame.method === "sessions.send" &&
            frame.params.sessionId === conversationId
          ) {
            sends.push(frame.params.ifSelection)
            if (sends.length === 1) {
              release = () => server.send(raw)
              return
            }
          }
          server.send(raw)
        })
      })
      await page.reload({ waitUntil: "domcontentloaded" })
      const dock = await openChat(page, conversationId)
      const prompt = "Keep this on my original model"
      const second = await context.people.owner.window("chromium")
      try {
        await openChat(second.page, conversationId)
        await sendFromDock(client, conversationId, dock, prompt)
        await waitFor(
          () => release !== undefined,
          Boolean,
          abort,
          "the first window's outbound send",
        )
        await sendSelection(selection, second.page)
        assert.deepEqual(second.errors(), [])
        assert.ok(release)
        release()
      } finally {
        await second.close()
      }
      const row = page.locator(chat.focusedPane).locator(".workspace-unsent[data-unsent]")
      const retry = row.getByRole("button", {
        name: `Send on ${current.displayName}`,
        exact: true,
      })
      await waitFor(
        () => retry.isVisible(),
        Boolean,
        abort,
        "retry on the original model",
      )
      assert.ok((await row.innerText()).includes("The model changed in another window"))
      const refused = await client.sessions.get({ sessionId: conversationId })
      assert.equal(refused.model, selection.target.modelId)
      assert.equal(
        refused.messages.some((message) => message.userText === prompt),
        false,
      )
      assert.equal(refused.pending.length, 0)
      const expected = { agent: source.kind, model: current.modelId }
      assert.deepEqual(sends, [expected])
      await queueModelReply(source)
      await retry.click()
      await waitFor(
        () => sends.length === 2,
        Boolean,
        abort,
        "the retry after the selection refresh",
      )
      const seen = new Set(refused.messages.map((message) => message.turnId))
      const view = await completedSelection(
        selection,
        page,
        prompt,
        seen,
        current.modelId,
      )
      assert.deepEqual(sends, [expected, expected])
      assert.equal(view.messages.length, 3)
      assert.equal(await row.count(), 0)
      assert.deepEqual(first.errors(), [])
    } finally {
      await first.close()
    }
  },
)
