import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { artifactsNamed, openChat, runTurn } from "../artifacts.ts"
import { chatRows } from "../library.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

export default story(
  {
    rule: "LIBRARY-001",
    scenario: "unpublish-removes-row",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const agent = world.agent("codex")
    const chat = await openChat(owner)

    await runTurn(
      owner,
      agent,
      chat,
      "publish a plan and a page",
      [
        writeFile("outputs/plan.md", "# Plan\n"),
        publish("outputs/plan.md"),
        writeFile("outputs/page.html", "<p>page</p>\n"),
        publish("outputs/page.html"),
      ],
      "published both",
      abort,
    )
    const { rows: both } = await waitFor(
      () => chatRows(owner, chat),
      (read) => read.rows.length === 2 && read.whole,
      abort,
      "artifact.library to list both artifacts, whole",
    )
    assert.deepEqual(
      both.map((row) => row.name),
      ["page.html", "plan.md"],
      "newest first",
    )
    const page = both.find((row) => row.name === "page.html")
    const plan = both.find((row) => row.name === "plan.md")
    assert.ok(page && plan)

    const [listedPlan] = await artifactsNamed(owner, chat, "plan.md")
    assert.equal(
      listedPlan?.artifactId,
      plan.artifactId,
      "a row is keyed by the artifact id",
    )
    assert.equal(plan.reach, "own")
    assert.equal(plan.kind, "document")
    assert.equal(page.kind, "page")
    assert.equal(plan.publisher, "agent")
    await owner.conversation.unpublish(chat, plan.artifactId)
    const { rows: after } = await waitFor(
      () => chatRows(owner, chat),
      (read) => read.rows.length === 1 && read.whole,
      abort,
      "the unpublished artifact's row to go from artifact.library",
    )
    assert.deepEqual(after, [page], "the other row stays as it was")
  },
)
