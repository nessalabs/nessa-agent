import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { runTurn } from "../artifacts.ts"
import { newChat } from "../../src/client-steps.ts"

export default story(
  {
    rule: "OUTLINE-001",
    scenario: "agent-told-to-start-with-headings",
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
    assert.match(told, /only its title and headings before you research or write/)
    assert.match(told, /from top to bottom, with edit_artifact/)
  },
)
