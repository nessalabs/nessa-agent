import assert from "node:assert/strict"
import { rmSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat, pickModel } from "../pages/chat.ts"
import { loseFirstSwitchAnswer } from "../pages/lost-switch-answer.ts"
import { seedSelection } from "../pages/model-selection.ts"
import { agentControlDir, sendFromDock } from "../turns.ts"

export default story(
  {
    rule: "MODEL-040",
    scenario: "lost-answer-replays-failure-code",
    needs: ["world.local", "agent.mock", "agent.mock.claude", "world.window.chromium"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex(), claude: mock.claude() },
    },
  },
  async (context) => {
    const { world, people, abort } = context
    assert.ok(world.gateway)
    const fault = join(agentControlDir(world.gateway.namespace, "claude"), "session-new")
    const {
      client,
      sessionId: conversationId,
      current,
      target,
      destination,
    } = await seedSelection(context, "codex", "claude")
    const window = await people.owner.window("chromium")
    const { page } = window
    try {
      const switchAnswer = await loseFirstSwitchAnswer(page, conversationId, abort)
      const dock = await openChat(page, conversationId)
      writeFileSync(fault, "")
      await pickModel(page, dock, target.displayName)
      const prompt = "Send this only after switching to Claude"
      await sendFromDock(client, conversationId, dock, prompt)
      const { answer } = await switchAnswer.lost()
      assert.equal(answer, "agent_sign_in_required")
      assert.ok(!(await switchAnswer.row.innerText()).includes("Not signed in"))
      rmSync(fault)
      const opens = async () =>
        (await destination.frames()).filter(
          ({ direction, frame }) =>
            direction === "received" &&
            (frame as { method?: string }).method === "session/new",
        ).length
      const beforeRetry = await opens()
      assert.ok(beforeRetry > 0)
      await switchAnswer.retry()
      await waitFor(
        () => switchAnswer.row.allInnerTexts(),
        (texts) => texts.some((text) => text.includes("Not signed in")),
        abort,
        "the replayed sign-in refusal",
      )
      assert.equal(await opens(), beforeRetry)
      const view = await client.sessions.get({ sessionId: conversationId })
      assert.equal(view.model, current.modelId)
      assert.equal(view.handoffs.length, 0)
      assert.equal(view.messages.length, 1)
      assert.equal(view.pending.length, 0)
      assert.deepEqual(window.errors(), [])
    } finally {
      rmSync(fault, { force: true })
      await window.close()
    }
  },
)
