import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { startPagesCloud } from "../pages-cloud.ts"
import { signInToPages } from "../pages/share-box.ts"
import { createChatInWindow } from "../pages/workspace.ts"
import { end, publish, publishPage, say, writeFile } from "../steps/artifacts.ts"
import { askToPublish } from "../steps/pages.ts"

const FIRST = "<!doctype html><title>Trip</title><p>Day one</p>\n"
const SECOND = "<!doctype html><title>Trip</title><p>Day two</p>\n"

export default story(
  {
    rule: "PAGEPUB-014",
    scenario: "agent-publishes-once-allowed-and-never-twice",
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
      await signInToPages(await people.owner.client(), abort)
      const client = await people.owner.app()
      const agent = world.agent("codex")
      const { page } = await people.owner.window("chromium")
      const chat = await createChatInWindow(
        page,
        client,
        agent,
        "open chat for a page",
        "ready to publish",
        abort,
      )

      const ask = (text: string, answer: "allow" | "deny") =>
        askToPublish({ cloud, client, page, chat, text, answer, abort })

      await agent.queueTurn({
        steps: [
          writeFile("trip.html", FIRST),
          publish("trip.html", undefined, { save: "kept" }),
          publishPage(
            "${kept.artifactId}",
            { access: "public", name: "trip" },
            { save: "page" },
          ),
          say("Address: ${page.url} version ${page.version}"),
          end,
        ],
      })
      cloud.loseNextSwitchAnswer()
      const said = await ask("publish the trip", "allow")
      const [made, ...others] = cloud.pages()
      assert.ok(made)
      assert.deepEqual(others, [], "one artifact has one page")
      const address = made.url
      assert.ok(address.startsWith("http://trip-eval-octo.localhost:"), address)
      assert.ok(said.includes(`Address: ${address} version 1`), `the agent said ${said}`)
      assert.equal(cloud.switches.length, 1, "a lost answer does not publish twice")
      assert.equal(cloud.served(made.page, "index.html"), FIRST)

      const artifact = (
        await client.calls.sessions.get({ conversationId: chat })
      ).artifacts?.find((each) => each.name === "trip.html")
      assert.ok(artifact, "the chat keeps the page's artifact")
      await agent.queueTurn({
        steps: [
          writeFile("trip.html", SECOND),
          publish("trip.html", {
            artifactId: artifact.artifactId,
            baseVersion: 1,
            replace: true,
          }),
          publishPage(artifact.artifactId, undefined, {
            save: "update",
            keepErrors: true,
          }),
          say("Update: ${update.error}"),
          end,
        ],
      })
      const refused = await ask("update the trip", "deny")
      assert.ok(refused.includes("Update: declined"), `the agent said ${refused}`)
      assert.equal(cloud.switches.length, 1, "a denied update publishes nothing")
      assert.equal(cloud.served(made.page, "index.html"), FIRST)

      await agent.queueTurn({
        steps: [
          publishPage(artifact.artifactId, undefined, { save: "update" }),
          say("Updated: ${update.url} version ${update.version}"),
          end,
        ],
      })
      const updated = await ask("publish it now", "allow")
      assert.ok(
        updated.includes(`Updated: ${address} version 2`),
        `the agent said ${updated}`,
      )
      assert.equal(cloud.switches.length, 2, "an allowed update publishes once")
      assert.equal(cloud.served(made.page, "index.html"), SECOND)
    } finally {
      await cloud.close()
    }
  },
)
