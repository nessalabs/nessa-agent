import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"
import { createChatInWindow, sendAndExpectReply } from "../pages/workspace.ts"

export default story(
  {
    rule: "ASIDE-001",
    scenario: "switch-and-talk-in-second-chat",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const window = await people.owner.window("chromium")
    const page = window.page

    const mainId = await createChatInWindow(
      page,
      client,
      agent,
      "open main conversation",
      "main conversation ready",
      abort,
    )

    const asideId = await createChatInWindow(
      page,
      client,
      agent,
      "open aside conversation",
      "aside conversation ready",
      abort,
    )

    await sendAndExpectReply(
      page,
      agent,
      "follow up in aside",
      "aside follow up answered",
      abort,
    )

    const asideView = await client.calls.sessions.get({ conversationId: asideId })
    assert.ok(
      JSON.stringify(asideView.messages).includes("aside follow up answered"),
      "aside conversation stored its follow-up reply",
    )

    const mainRow = chatRow(page, mainId).first()
    await waitFor(
      () => mainRow.count(),
      (count) => count > 0,
      abort,
      "main conversation row to remain listed",
    )
    await mainRow.click()
    await waitFor(
      () => page.getByText("main conversation ready").count(),
      (count) => count > 0,
      abort,
      "main conversation transcript to show again",
    )

    assert.deepEqual(window.errors(), [])
  },
)
