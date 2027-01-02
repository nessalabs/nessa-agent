import assert from "node:assert/strict"

import { gateway, mock, story } from "../../src/index.ts"
import { newChat } from "../../src/client-steps.ts"
import { existsSync } from "node:fs"
import { join } from "node:path"
import { projectOf, repository } from "../chats-with-a-base.ts"
import {
  endedTurn,
  filesOf,
  keptTurns,
  startTurn,
  turnThatWrites,
  edits,
  writesUnreported,
} from "../turns-that-write.ts"
import { waitFor } from "../../src/index.ts"

export default story(
  {
    rule: "TURNKEEP-004",
    scenario: "two-chats-at-once-through-the-gateway",
    needs: ["world.local", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const claude = world.agent("claude")
    const { folder, remove } = repository(world.id)
    try {
      const projectId = await projectOf(client, folder)
      const base = { branch: "main", ownCopy: false }
      const ours = (await newChat(client, { projectId, base })).sessionId
      const theirs = (await newChat(client, { projectId, base })).sessionId
      const text = await startTurn(client, claude, ours, [
        ...edits({ "ours.txt": "ours\n" }),
        { do: "pause", ms: 6_000 },
        ...edits({ "a.txt": "ours, later\n" }),
        ...writesUnreported({ "unsaid.txt": "by a command\n" }),
        { do: "end" },
      ])
      await waitFor(
        async () => existsSync(join(folder, "ours.txt")),
        (written) => written,
        abort,
        "our turn to be under way",
      )
      const files = { "theirs.txt": "theirs\n" }
      const other = await turnThatWrites(client, claude, theirs, files, abort)
      const own = await endedTurn(client, ours, text, abort)
      assert.equal(own.status, "completed")
      await keptTurns(client, ours, abort)
      await keptTurns(client, theirs, abort)

      const mine = await filesOf(client, ours, own.turnId)
      assert.deepEqual(mine.items?.map(({ path }) => path).sort(), ["a.txt", "ours.txt"])
      assert.deepEqual(mine.others?.items, [
        { path: "theirs.txt", sessionId: theirs },
        { path: "unsaid.txt" },
      ])
      const their = await filesOf(client, theirs, other)
      assert.deepEqual(
        their.items?.map(({ path }) => path),
        ["theirs.txt"],
      )
    } finally {
      remove()
    }
  },
)
