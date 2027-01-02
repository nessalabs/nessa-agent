import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { answerOnCard, asksToRun } from "../command-asks.ts"
import { openChat } from "../pages/chat.ts"
import { replyText, seedConversation, sendFromDock, waitForTurn } from "../turns.ts"

const ALWAYS = "Always allow this command"

export default story(
  {
    rule: "LASTING-001",
    scenario: "always-on-a-command-in-a-chat",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const { conversationId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "seed lasting permission conversation",
      abort,
      "ask",
    )
    const { page } = await people.owner.window("chromium")
    const dock = await openChat(page, conversationId)
    const answer = (button: string, offersAlways: boolean) =>
      answerOnCard(client, page, conversationId, button, abort, async (card) => {
        assert.equal(
          await card.getByRole("button", { name: ALWAYS, exact: true }).count(),
          offersAlways ? 1 : 0,
        )
      })

    await codex.queueTurn({
      steps: [
        asksToRun("npm test"),
        asksToRun("npm test"),
        asksToRun("npm run deploy"),
        asksToRun("git push origin main"),
        { do: "end" },
      ],
    })
    const prompt = "test it, deploy it and push it"
    const before = await sendFromDock(client, conversationId, dock, prompt)
    await answer(ALWAYS, true)
    await answer("Deny", true)
    await answer("Deny", false)
    const { turn } = await waitForTurn(
      client,
      conversationId,
      before,
      prompt,
      abort,
      "the four commands to be answered",
    )
    assert.equal(
      replyText(turn),
      "Ran npm test. Ran npm test. Skipped npm run deploy. Skipped git push origin main. ",
    )
    const { items } = await client.sessions.listPermissionRules({
      requestId: "lasting-rules",
    })
    assert.deepEqual(
      items.map(({ effect, reach, target }) => ({ effect, reach, target })),
      [{ effect: "allow", reach: "command", target: "npm test" }],
    )
  },
)
