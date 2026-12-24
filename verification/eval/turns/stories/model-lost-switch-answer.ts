import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { openChat, pickModel } from "../pages/chat.ts"
import { loseFirstSwitchAnswer } from "../pages/lost-switch-answer.ts"
import {
  assertHandoff,
  completedSelection,
  queueModelReply,
  seedSelection,
} from "../pages/model-selection.ts"
import { sendFromDock } from "../turns.ts"

export default story(
  {
    rule: "MODEL-033",
    scenario: "s17-replay-terminal",
    needs: ["world.local", "agent.mock", "agent.mock.claude", "world.window.chromium"],
    world: {
      gateway: gateway.local(),
      agents: { claude: mock.claude(), codex: mock.codex() },
    },
  },
  async (context) => {
    const selection = await seedSelection(context, "claude", "codex")
    const { client, sessionId: conversationId, target, destination, abort } = selection
    const window = await context.people.owner.window("chromium")
    const { page } = window
    try {
      const switchAnswer = await loseFirstSwitchAnswer(page, conversationId, abort)
      const dock = await openChat(page, conversationId)
      await pickModel(page, dock, target.displayName)
      const prompt = "Continue after reconnecting"
      const seen = await sendFromDock(client, conversationId, dock, prompt)
      const { requestId, answer } = await switchAnswer.lost()
      assert.partialDeepStrictEqual(answer, {
        requestId,
        applied: true,
        approvalMode: "ask",
      })
      const applied = await client.sessions.get({ sessionId: conversationId })
      assert.equal(applied.handoffs.length, 1)
      assert.equal(applied.model, target.modelId)
      assert.equal(applied.messages.length, 1)
      assert.equal(applied.pending.length, 0)
      await queueModelReply(destination)
      await switchAnswer.retry()
      const view = await completedSelection(selection, page, prompt, seen)
      assert.deepEqual(view.handoffs, applied.handoffs)
      await assertHandoff(selection, page, view)
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
