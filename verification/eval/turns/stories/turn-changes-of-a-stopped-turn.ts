import assert from "node:assert/strict"
import { existsSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story } from "../../src/index.ts"
import { chatThatSaysItsFolder, projectOf, repository } from "../chats-with-a-base.ts"
import { stopTurnOf } from "../../src/client-steps.ts"
import {
  endedTurn,
  keptTurns,
  startTurn,
  turnThatWrites,
  edits,
} from "../turns-that-write.ts"
import { waitFor } from "../../src/index.ts"

export default story(
  {
    rule: "TURNKEEP-001",
    scenario: "a-stopped-turn-keeps-what-it-wrote",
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
      const text = await startTurn(client, claude, sessionId, [
        ...edits({ "made.txt": "before the stop\n" }),
        { do: "wait-cancel" },
      ])
      await waitFor(
        async () => existsSync(join(own, "made.txt")),
        (written) => written,
        abort,
        "the turn to write",
      )
      const view = await client.sessions.get({ sessionId })
      const running = view.messages.find((each) => each.userText === text)
      assert.ok(running)
      await stopTurnOf(client, { sessionId, turnId: running.turnId })
      const next = await turnThatWrites(
        client,
        claude,
        sessionId,
        { "next.txt": "n\n" },
        abort,
      )
      const stopped = await endedTurn(client, sessionId, text, abort)
      assert.equal(stopped.status, "cancelled")
      const turns = (await keptTurns(client, sessionId, abort)).slice(-2)
      assert.deepEqual(
        turns.map((each) => [each.turnId, each.state, each.changed]),
        [
          [stopped.turnId, "kept", { files: 1, additions: 1, deletions: 0 }],
          [next, "kept", { files: 1, additions: 1, deletions: 0 }],
        ],
      )
    } finally {
      remove()
    }
  },
)
