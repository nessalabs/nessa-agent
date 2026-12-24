import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { answerReviewCard } from "../../turns/pages/chat.ts"
import { artifactsNamed } from "../artifacts.ts"
import { startPagesCloud } from "../pages-cloud.ts"
import { signInToPages } from "../pages/share-box.ts"
import { createChatInWindow } from "../pages/workspace.ts"
import { end, publish, publishPage, say, writeFile } from "../steps/artifacts.ts"

const html = (...days: readonly string[]): string =>
  `<!doctype html><title>Trip</title><p>${days.join(", ")}</p>\n`

export default story(
  {
    rule: "PAGEBUILD-007",
    scenario: "an-agent-behind-another-builder-publishes-nothing",
    needs: ["world.local", "world.window.chromium", "agent.mock", "artifact.versions"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const cloud = await startPagesCloud(() => world.clock.wallNow())
    try {
      await world.server.restart({
        env: { NESSA_CLOUD_APP: cloud.writeConfig(world.server.directory) },
      })
      await signInToPages(await people.owner.client(), abort)
      const client = await people.owner.app()
      const agent = world.agent("codex")
      const { page, errors } = await people.owner.window("chromium")
      const chat = await createChatInWindow(
        page,
        client,
        agent,
        "open chat for a page",
        "ready to publish",
        abort,
      )
      const asks = async (text: string, steps: readonly unknown[]): Promise<string> => {
        await agent.queueTurn({ steps: [...steps, end] })
        const before = new Set(
          (await client.calls.sessions.get({ conversationId: chat })).messages.map(
            (each) => each.executionId,
          ),
        )
        const newTurns = async () =>
          (await client.calls.sessions.get({ conversationId: chat })).messages.filter(
            (each) => !before.has(each.executionId),
          )
        await page.getByRole("textbox", { name: "Message" }).first().fill(text)
        await page.getByRole("button", { name: "Send" }).first().click()
        await waitFor(
          async () =>
            (await client.calls.sessions.get({ conversationId: chat })).permissions
              ?.length ?? 0,
          (open) => open === 1,
          abort,
          "the publish card to open",
        )
        await answerReviewCard(client, page, chat, "allow", abort)
        const turns = await waitFor(
          newTurns,
          (all) => all.some((each) => each.status === "completed"),
          abort,
          `the turn "${text}" to complete`,
        )
        return turns
          .flatMap((each) => each.parts ?? [])
          .map((part) => part.text ?? "")
          .join("")
      }
      const newest = async () => {
        const [made] = await artifactsNamed(client, chat, "trip.html")
        assert.ok(made, "the chat keeps the page's artifact")
        return made
      }
      const next = async (text: string, answered: "error" | "version") => {
        const { artifactId, version } = await newest()
        return [
          writeFile("trip.html", text),
          publish("trip.html", { artifactId, baseVersion: version, replace: true }),
          publishPage(artifactId, undefined, { save: "update", keepErrors: true }),
          say(`Update: \${update.${answered}}`),
        ]
      }

      await asks("publish the trip", [
        writeFile("trip.html", html("one")),
        publish("trip.html", undefined, { save: "kept" }),
        publishPage("${kept.artifactId}", { access: "public", name: "trip" }),
        say("published"),
      ])
      const [made] = cloud.pages()
      assert.ok(made)

      cloud.publishAs("Maya", made.page, html("one", "Maya's"))
      const refused = await asks("add my day", await next(html("one", "mine"), "error"))
      assert.match(refused, /Update: stale_change/, `the agent said ${refused}`)
      assert.equal(cloud.switches.length, 1, "nothing of the agent's went live")
      assert.equal(cloud.served(made.page, "index.html"), html("one", "Maya's"))

      const { version: over } = await newest()
      const taken = await client.calls.cloud.createPageArtifact(
        { pageId: made.page, access: "public", over },
        { requestId: randomUUID() },
      )
      assert.equal(taken.version, over + 1)
      const shown = await newest()
      assert.equal(shown.version, taken.version, "the chat shows what was taken in")

      const both = html("one", "Maya's", "mine")
      const updated = await asks("put both in", await next(both, "version"))
      assert.match(updated, new RegExp(`Update: .*${taken.version + 1}`))
      assert.equal(cloud.switches.length, 2)
      assert.equal(cloud.served(made.page, "index.html"), both)

      const theirs = cloud.shareAppOf("Sam", "quiz", html("quiz"))
      const quiz = await client.calls.cloud.createPageArtifact(
        { pageId: theirs, access: "public" },
        { requestId: randomUUID() },
      )
      assert.equal(quiz.version, 1)
      const standing = await client.calls.cloud.getPageStanding({ pageId: theirs })
      assert.equal(standing.artifactId, quiz.artifactId)
      assert.equal(standing.hasLive, true, "Sam's app is here to build on")
      assert.deepEqual(errors(), [])
    } finally {
      await cloud.close()
    }
  },
)
