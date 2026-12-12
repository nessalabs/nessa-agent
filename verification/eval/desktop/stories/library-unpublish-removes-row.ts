import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { artifactsNamed, openChat, runTurn } from "../artifacts.ts"
import { listedRows, listingFile, owed } from "../library.ts"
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
    const listing = listingFile(world.server.directory)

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
    const both = await waitFor(
      () => listedRows(listing, chat),
      (rows) => rows.length === 2 && !owed(listing, chat),
      abort,
      "both artifacts listed and the chat no longer owed",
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
      plan.artifact,
      "a row is keyed by the artifact id",
    )
    await owner.conversation.unpublish(chat, plan.artifact)
    const after = await waitFor(
      () => listedRows(listing, chat),
      (rows) => rows.length === 1 && !owed(listing, chat),
      abort,
      "the unpublished artifact's row to go",
    )
    assert.deepEqual(after, [page], "the other row stays, with its seq")
  },
)
