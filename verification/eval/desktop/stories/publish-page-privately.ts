import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { startPagesCloud } from "../pages-cloud.ts"
import { signInToPages } from "../pages/share-box.ts"
import { createChatInWindow } from "../pages/workspace.ts"
import { end, publish, publishPage, say, writeFile } from "../steps/artifacts.ts"
import { askToPublish } from "../steps/pages.ts"

const FIRST = "<!doctype html><title>Surprise party</title><p>Hide at six</p>\n"
const SECOND = "<!doctype html><title>Surprise party</title><p>Hide at seven</p>\n"

export default story(
  {
    rule: "PAGEPUB-016",
    scenario: "a-private-page-stays-private",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const cloud = await startPagesCloud(() => world.clock.wallNow())
    try {
      await world.server.restart({
        env: {
          NESSA_CLOUD_APP: cloud.writeConfig(world.server.directory),
        },
      })
      const owner = await people.owner.client()
      await signInToPages(owner, abort)
      const client = await people.owner.app()
      const agent = world.agent("codex")
      const { page } = await people.owner.window("chromium")
      const chat = await createChatInWindow(
        page,
        client,
        agent,
        "open chat for a private page",
        "ready to publish",
        abort,
      )
      const allow = (text: string) =>
        askToPublish({ cloud, client, page, chat, text, answer: "allow", abort })

      await agent.queueTurn({
        steps: [
          writeFile("surprise.html", FIRST),
          publish("surprise.html", undefined, { save: "kept" }),
          publishPage("${kept.artifactId}", { access: "private" }, { save: "page" }),
          say("Version ${page.version}"),
          end,
        ],
      })
      const said = await allow("publish the party privately")
      assert.ok(said.includes("Version 1"), said)
      const artifact = (await client.sessions.get({ sessionId: chat })).artifacts?.find(
        (each) => each.name === "surprise.html",
      )
      assert.ok(artifact, "the chat keeps the page's artifact")
      const [made, ...others] = cloud.pages()
      assert.ok(made)
      assert.deepEqual(others, [], "one artifact has one page")

      const { summary } = (await client.cloud.getPage({ pageId: made.page })).page
      assert.equal(summary.access, "private")
      assert.equal(summary.link, undefined, "no link opens it for others")
      assert.equal(cloud.reachOf(made.page), "private")
      assert.equal(cloud.served(made.page, "index.html"), FIRST)

      await agent.queueTurn({
        steps: [
          writeFile("surprise.html", SECOND),
          publish("surprise.html", {
            artifactId: artifact.artifactId,
            baseVersion: 1,
            replace: true,
          }),
          publishPage(artifact.artifactId, undefined, { save: "update" }),
          say("Version ${update.version}"),
          end,
        ],
      })
      const updated = await allow("an hour later")
      assert.ok(updated.includes("Version 2"), updated)
      assert.equal(cloud.reachOf(made.page), "private")
      assert.equal(cloud.served(made.page, "index.html"), SECOND)
    } finally {
      await cloud.close()
    }
  },
)
