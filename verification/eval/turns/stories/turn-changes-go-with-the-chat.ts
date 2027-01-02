import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { chatThatSaysItsFolder, projectOf, repository } from "../chats-with-a-base.ts"
import { keptTurns, turnThatWrites } from "../turns-that-write.ts"
import { waitFor } from "../../src/index.ts"

export default story(
  {
    rule: "TURNKEEP-006",
    scenario: "deleting-through-the-gateway",
    needs: ["world.local", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const claude = world.agent("claude")
    const { folder, gitIn, remove } = repository(world.id)
    try {
      const projectId = await projectOf(client, folder)
      const { sessionId } = await chatThatSaysItsFolder(
        client,
        claude,
        { projectId, base: { branch: "main", ownCopy: true } },
        abort,
      )
      const kept = () => gitIn(folder, "for-each-ref", "refs/nessa/turns")
      await turnThatWrites(client, claude, sessionId, { "a.txt": "x\n" }, abort)
      await keptTurns(client, sessionId, abort)
      assert.notEqual(kept(), "")
      await client.sessions.delete({ sessionId })
      await waitFor(
        async () => kept(),
        (refs) => refs === "",
        abort,
        "the turns to go",
      )
    } finally {
      remove()
    }
  },
)
