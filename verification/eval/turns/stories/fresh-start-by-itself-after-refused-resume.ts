import assert from "node:assert/strict"
import { rmSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story } from "../../src/index.ts"
import { agentControlDir, seedConversation, waitForTurn } from "../turns.ts"
import { sendText } from "../../src/client-steps.ts"

export default story(
  {
    rule: "FRESH-005",
    scenario: "eval-fresh-by-itself",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    assert.ok(world.gateway)
    let client = await people.owner.app()
    const codex = world.agent("codex")
    const seedText = "seed fresh by itself chat"
    const { conversationId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      seedText,
      abort,
    )

    await world.server.restart()
    client = await people.owner.app()
    const resumeFault = join(
      agentControlDir(world.gateway.namespace, "codex"),
      "session-resume",
    )
    writeFileSync(resumeFault, "")
    try {
      const framesBefore = (await codex.frames()).length
      const before = await client.sessions.get({ sessionId: conversationId })
      const seen = new Set(before.messages.map((each) => each.turnId))
      await codex.queueTurn({
        steps: [{ do: "text", chunks: ["Answered in the new session."] }, { do: "end" }],
      })
      const prompt = "message after refused resume"
      await sendText(client, conversationId, prompt)
      const { turn } = await waitForTurn(
        client,
        conversationId,
        seen,
        prompt,
        abort,
        "the message to complete in a new session",
      )
      assert.equal(turn.status, "completed")

      const view = await client.sessions.get({ sessionId: conversationId })
      assert.equal(view.lifecycle.failure, undefined)
      const restarts = view.handoffs.filter((each) => each.kind === "restart")
      assert.equal(restarts.length, 1)
      assert.equal(restarts[0]?.to?.agent, "codex")

      const sent = (await codex.frames())
        .slice(framesBefore)
        .filter((each) => each.direction === "received")
        .map((each) => JSON.stringify(each.frame))
      const resumes = sent.filter((frame) => frame.includes('"session/resume"')).length
      const news = sent.filter((frame) => frame.includes('"session/new"')).length
      assert.equal(resumes, 1, "the saved session is asked for once")
      assert.equal(news, 1, "one new session is opened by itself")
      assert.ok(
        sent.some(
          (frame) => frame.includes('"session/prompt"') && frame.includes(seedText),
        ),
        "the new session is given the earlier turns",
      )
    } finally {
      rmSync(resumeFault, { force: true })
    }
  },
)
