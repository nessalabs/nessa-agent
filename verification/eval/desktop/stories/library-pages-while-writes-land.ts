import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat, revise, runTurn } from "../artifacts.ts"
import { libraryPage, libraryRows } from "../library.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

export default story(
  {
    rule: "LIBRARY-005",
    scenario: "pages-while-writes-land",
    needs: ["world.local", "agent.mock", "artifact.library"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.client()
    const agent = world.agent("codex")
    const chat = await openChat(owner)
    await runTurn(
      owner,
      agent,
      chat,
      "publish three notes",
      [
        writeFile("outputs/a.md", "# A\n"),
        publish("outputs/a.md"),
        writeFile("outputs/b.md", "# B\n"),
        publish("outputs/b.md"),
        writeFile("outputs/c.md", "# C\n"),
        publish("outputs/c.md"),
      ],
      "published three",
      abort,
    )
    const listed = await waitFor(
      () => libraryRows(owner),
      (read) => read.rows.length === 3 && read.whole,
      abort,
      "the three notes to be listed",
    )
    assert.deepEqual(
      listed.rows.map((row) => row.name),
      ["c.md", "b.md", "a.md"],
    )
    const a = listed.rows.find((row) => row.name === "a.md")
    assert.ok(a)

    const first = await libraryPage(owner, { limit: 1 })
    assert.deepEqual(
      first.rows.map((row) => row.name),
      ["c.md"],
    )
    assert.ok(first.next, "a full page names where the next starts")

    await revise(owner, chat, a.artifactId, 1, "# A, again\n")
    await runTurn(
      owner,
      agent,
      chat,
      "publish one more",
      [writeFile("outputs/d.md", "# D\n"), publish("outputs/d.md")],
      "published d",
      abort,
    )
    const after = await waitFor(
      () => libraryRows(owner),
      (read) =>
        read.whole &&
        read.rows.some((row) => row.name === "d.md") &&
        read.rows.some((row) => row.name === "a.md" && row.version === 2),
      abort,
      "the revise and the new publish to be listed",
    )

    const walked = [...first.rows]
    let next: Awaited<ReturnType<typeof libraryPage>>["next"] = first.next
    while (next) {
      const page = await owner.calls.artifacts.list({
        sort: "newest",
        limit: 1,
        cursor: next,
      })
      walked.push(...page.rows)
      next = page.next
    }
    assert.deepEqual(
      walked.map((row) => `${row.name}@${row.version}`),
      ["c.md@1", "b.md@1"],
      "the walk gives each row that kept its head once, and nothing written during it twice",
    )
    assert.deepEqual(
      after.rows.map((row) => `${row.name}@${row.version}`),
      ["d.md@1", "a.md@2", "c.md@1", "b.md@1"],
      "a fresh first page shows what landed during the walk, newest first",
    )
  },
)
