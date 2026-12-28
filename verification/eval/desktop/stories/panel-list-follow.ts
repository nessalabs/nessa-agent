import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

export default story(
  {
    rule: "PANELLIST-001",
    scenario: "external-catalogue-create-archive-unarchive-and-delete-follow",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const windowHandle = await people.owner.window("chromium", { host: "desktop" })
    const { page } = windowHandle

    await page.setViewportSize({ width: 1280, height: 800 })
    const conversationId = randomUUID()
    await agent.queueTurn({
      steps: [{ do: "text", chunks: ["panel list follow reply"] }, { do: "end" }],
    })
    await newChat(client, { sessionId: conversationId, agent: agent.kind })
    await sendText(client, conversationId, "Panel catalogue first")
    await waitFor(
      async () => {
        const view = await client.sessions.get({ sessionId: conversationId })
        return view.messages.at(-1)?.status === "completed"
      },
      (done) => done,
      abort,
      "external conversation turn to complete",
    )

    const row = chatRow(page, conversationId)
    await waitFor(
      () => row.count(),
      (count) => count > 0,
      abort,
      "externally created conversation to appear in window list",
    )

    await client.sessions.archive({ sessionId: conversationId })
    await waitFor(
      () => row.count(),
      (count) => count === 0,
      abort,
      "externally archived conversation to leave active list",
    )

    await client.sessions.unarchive({ sessionId: conversationId })
    await waitFor(
      () => row.count(),
      (count) => count > 0,
      abort,
      "externally unarchived conversation to return to active list",
    )

    await client.sessions.delete({ sessionId: conversationId })
    await waitFor(
      () => row.count(),
      (count) => count === 0,
      abort,
      "externally deleted conversation to leave list",
    )

    assert.deepEqual(windowHandle.errors(), [])
  },
)
