import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { runTurn } from "../artifacts.ts"
import { newChat } from "../../src/client-steps.ts"

export default story(
  {
    rule: "THREAD-012",
    scenario: "agent-told-to-name-threads",
    needs: ["world.local", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const { sessionId: conversationId } = await newChat(owner, { agent: "claude" })
    const told = await runTurn(
      owner,
      world.agent("claude"),
      conversationId,
      "what were you told",
      [],
      "${session.systemPrompt}",
      abort,
    )
    assert.match(told, /write its full threadId in backticks/)
    assert.match(told, /all 36 characters and never shortened/)
  },
)
