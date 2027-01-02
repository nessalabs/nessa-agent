import assert from "node:assert/strict"
import { existsSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story } from "../../src/index.ts"
import { newChat } from "../../src/client-steps.ts"
import { chatThatSaysItsFolder, projectOf, repository } from "../chats-with-a-base.ts"
import { turnThatWrites } from "../turns-that-write.ts"

export default story(
  {
    rule: "TURNKEEP-001",
    scenario: "kept-through-the-gateway",
    needs: ["world.local", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const claude = world.agent("claude")
    const { folder, remove } = repository(world.id)
    const turnsOf = async (sessionId: string) =>
      (await client.sessions.listChangeTurns({ sessionId })).items
    try {
      const projectId = await projectOf(client, folder)
      const { sessionId, folder: own } = await chatThatSaysItsFolder(
        client,
        claude,
        { projectId, base: { branch: "main", ownCopy: true } },
        abort,
      )
      writeFileSync(join(own, "by-hand.txt"), "between two turns\n")
      const files = { "a.txt": "the turn's\n", "made.txt": "one\ntwo\n" }
      const first = await turnThatWrites(client, claude, sessionId, files, abort)
      const second = await turnThatWrites(client, claude, sessionId, {}, abort)

      const turns = await turnsOf(sessionId)
      assert.deepEqual(
        turns.slice(-2).map((each) => [each.turnId, each.state, each.changed]),
        [
          [first, "ready", { files: 2, additions: 3, deletions: 1 }],
          [second, "ready", { files: 0, additions: 0, deletions: 0 }],
        ],
      )

      writeFileSync(join(own, "made.txt"), "changed since\n")
      const change = await client.sessions.listChanges({ sessionId, turnId: first })
      assert.equal(change.state, "ready")
      assert.deepEqual(change.items?.map(({ path }) => path).sort(), [
        "a.txt",
        "made.txt",
      ])

      const shared = await newChat(client, {
        projectId,
        base: { branch: "main", ownCopy: false },
      })
      const reported = await turnThatWrites(
        client,
        claude,
        shared.sessionId,
        { "shared.txt": "the agent's\n" },
        abort,
      )
      assert.ok(existsSync(join(folder, "shared.txt")))
      const last = (await turnsOf(shared.sessionId)).at(-1)
      assert.deepEqual([last?.turnId, last?.changed?.files], [reported, 1])
    } finally {
      remove()
    }
  },
)
