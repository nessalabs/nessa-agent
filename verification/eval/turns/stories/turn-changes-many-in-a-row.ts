import assert from "node:assert/strict"

import { gateway, mock, story } from "../../src/index.ts"
import { join } from "node:path"
import { writeFileSync } from "node:fs"
import { chatThatSaysItsFolder, projectOf, repository } from "../chats-with-a-base.ts"
import { filesOf, keptTurns, turnThatWrites } from "../turns-that-write.ts"

export default story(
  {
    rule: "TURNKEEP-001",
    scenario: "many-turns-in-a-row",
    needs: ["world.local", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const claude = world.agent("claude")
    const { folder, remove } = repository(world.id)
    try {
      const projectId = await projectOf(client, folder)
      const { sessionId, folder: own } = await chatThatSaysItsFolder(
        client,
        claude,
        { projectId, base: { branch: "main", ownCopy: true } },
        abort,
      )
      const ran: string[] = []
      for (let nth = 0; nth < 15; nth += 1) {
        const files = { [`made-${nth}.txt`]: "x\n", "a.txt": `turn ${nth}\n` }
        ran.push(await turnThatWrites(client, claude, sessionId, files, abort))
        if (nth % 3 === 0) writeFileSync(join(own, `by-hand-${nth}.txt`), "mine\n")
      }
      const turns = (await keptTurns(client, sessionId, abort)).slice(-ran.length)
      assert.deepEqual(
        turns.map(({ turnId }) => turnId),
        ran,
      )
      for (const [nth, turnId] of ran.entries()) {
        const change = await filesOf(client, sessionId, turnId)
        const paths = change.items?.map(({ path }) => path).sort() ?? []
        const own = paths.filter((path) => !path.startsWith("by-hand-"))
        assert.deepEqual(own, ["a.txt", `made-${nth}.txt`])
      }
    } finally {
      remove()
    }
  },
)
