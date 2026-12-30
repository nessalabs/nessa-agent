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

const ALWAYS = "Always allow this command"

const asksToRun = (command: string) => ({
  do: "permission",
  title: "mcp.nessa.shell",
  kind: "execute",
  rawInput: { server: "nessa", tool: "shell", arguments: { command } },
  allow: [{ do: "text", chunks: [`Ran ${command}. `] }],
  deny: [{ do: "text", chunks: [`Skipped ${command}. `] }],
})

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
    const open = async () =>
      (await client.sessions.get({ sessionId: conversationId })).permissions?.[0]
        ?.reviewId
    const answer = async (button: string, offersAlways: boolean) => {
      const review = await waitFor(
        open,
        (found) => found !== undefined,
        abort,
        `the question to answer with ${button}`,
      )
      assert.ok(review)
      const card = page.locator(chat.reviewCard(review)).first()
      const pressed = card.getByRole("button", { name: button, exact: true })
      await pressed.waitFor({ state: "visible", timeout: STEP_MS })
      assert.equal(
        await card.getByRole("button", { name: ALWAYS, exact: true }).count(),
        offersAlways ? 1 : 0,
      )
      await pressed.click({ timeout: STEP_MS })
      await waitFor(
        open,
        (found) => found !== review,
        abort,
        `the question to close after ${button}`,
      )
    }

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
