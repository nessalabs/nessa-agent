import assert from "node:assert/strict"
import { existsSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story } from "../../src/index.ts"
import { chatThatSaysItsFolder, projectOf, repository } from "../chats-with-a-base.ts"
import {
  filesOf,
  keptTurns,
  startTurn,
  turnThatWrites,
  edits,
} from "../turns-that-write.ts"
import { waitFor } from "../../src/index.ts"

export default story(
  {
    rule: "TURNKEEP-001",
    scenario: "a-turn-goes-on-after-a-kill",
    needs: ["world.local", "agent.mock", "agent.mock.claude", "fault.kill"],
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
        ...edits({ "a.txt": "half done\n" }),
        { do: "wait-cancel" },
      ])
      await waitFor(
        async () =>
          existsSync(join(own, "a.txt")) &&
          readFileSync(join(own, "a.txt"), "utf8") === "half done\n",
        (written) => written,
        abort,
        "the first half of the turn",
      )
      await world.faults.kill("gateway", "SIGKILL")
      await claude.queueTurn({
        steps: [...edits({ "b.txt": "the rest\n" }), { do: "end" }],
      })
      await world.faults.restart("gateway")

      const again = await people.owner.app()
      const wentOn = await waitFor(
        async () => {
          const view = await again.sessions.get({ sessionId }).catch(() => undefined)
          const from = view?.messages.find((each) => each.userText === text)
          return view?.messages.find(
            (each) => each.resumedFrom === from?.turnId && each.status === "completed",
          )
        },
        (turn) => turn !== undefined,
        abort,
        "the turn to go on after the kill",
      )
      assert.ok(wentOn?.resumedFrom)
      const next = await turnThatWrites(
        again,
        claude,
        sessionId,
        { "c.txt": "next\n" },
        abort,
      )
      const turns = (await keptTurns(again, sessionId, abort)).slice(-2)
      assert.deepEqual(
        turns.map((each) => [each.turnId, each.state, each.changed?.files]),
        [
          [wentOn.turnId, "kept", 2],
          [next, "kept", 1],
        ],
      )
      const change = await filesOf(again, sessionId, wentOn.resumedFrom)
      assert.deepEqual(change.items?.map(({ path }) => path).sort(), ["a.txt", "b.txt"])
    } finally {
      remove()
    }
  },
)
