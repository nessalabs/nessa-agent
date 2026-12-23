import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat, runTurn } from "../artifacts.ts"
import {
  artifactStoreFile,
  libraryRows,
  plantUnreadableChats,
  type LibraryRow,
} from "../library.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

const UNREADABLE_CHATS = 5_000
const PAGE_BUDGET_MS = 2_000

export default story(
  {
    rule: "LIBRARY-007",
    scenario: "bounded-over-many-chats",
    needs: ["world.local", "agent.mock", "artifact.library"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.client()
    const chat = await openChat(owner)
    await runTurn(
      owner,
      world.agent("codex"),
      chat,
      "publish two notes",
      [
        writeFile("outputs/one.md", "# One\n"),
        publish("outputs/one.md"),
        writeFile("outputs/two.md", "# Two\n"),
        publish("outputs/two.md"),
      ],
      "published two",
      abort,
    )
    const listed = await waitFor(
      () => libraryRows(owner),
      (read) => read.rows.length === 2 && read.whole,
      abort,
      "both notes listed",
    )
    const one = listed.rows.find((row) => row.name === "one.md")
    assert.ok(one, "one.md is listed")
    assert.deepEqual(
      await owner.calls.artifacts.markOpened({
        conversationId: chat,
        artifactId: one.artifactId,
      }),
      { marked: true },
    )
    plantUnreadableChats(artifactStoreFile(world.server.directory), UNREADABLE_CHATS)

    const expected = {
      newest: ["two.md", "one.md"],
      recent: ["one.md", "two.md"],
    } as const
    for (const sort of ["newest", "recent"] as const) {
      const walked: LibraryRow[] = []
      let cursor: Parameters<typeof owner.calls.artifacts.list>[0]["cursor"]
      let pages = 0
      do {
        const started = world.clock.wallNow()
        const page = await owner.calls.artifacts.list({ sort, limit: 50, cursor })
        const took = world.clock.wallNow() - started
        assert.ok(
          took < PAGE_BUDGET_MS,
          `a ${sort} page over ${UNREADABLE_CHATS} chats the owner may not read took ${took} ms`,
        )
        walked.push(...page.rows)
        cursor = page.next
        pages += 1
      } while (cursor)
      assert.ok(
        pages >= 2,
        `a ${sort} page stops at its scan budget and names where to go on`,
      )
      assert.deepEqual(
        walked.map((row) => [row.conversationId, row.name]),
        expected[sort].map((name) => [chat, name]),
        `${sort}: every row of the owner's chat, once, and nothing of the others`,
      )
    }
  },
)
