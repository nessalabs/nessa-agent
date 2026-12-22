import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import type { PersonClient } from "../../src/index.ts"
import { answerReviewCard } from "../../turns/pages/chat.ts"
import { writeCloudConfig } from "../nessa-cloud-config.ts"
import { startPagesCloud } from "../pages-cloud.ts"
import { createChatInWindow } from "../pages/workspace.ts"
import { end, publish, publishPage, say, writeFile } from "../steps/artifacts.ts"

const FIRST = "<!doctype html><title>Trip</title><p>Day one</p>\n"
const SECOND = "<!doctype html><title>Trip</title><p>Day two</p>\n"

async function signIn(client: PersonClient, abort: AbortSignal): Promise<void> {
  await client.vault.setup("eval-pages-vault-passphrase")
  const { signIn: started } = await client.nessaCloud.signIn()
  assert.ok(started?.url, "the gateway names where to sign in")
  await fetch(started.url, { signal: abort })
  await waitFor(
    () => client.nessaCloud.status(),
    (status) => status.state === "connected",
    abort,
    "the gateway to be signed in to Nessa Cloud",
  )
}

export default story(
  {
    rule: "PAGEPUB-014",
    scenario: "agent-publishes-once-allowed-and-never-twice",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const cloud = await startPagesCloud(() => world.clock.wallNow())
    const address = `http://trip-eval-octo.${new URL(cloud.pagesUrl).host}/`
    try {
      await world.server.restart({
        env: {
          NESSA_CLOUD_APP: writeCloudConfig(
            world.server.directory,
            cloud.origin,
            cloud.issuerPublicKey,
            cloud.pagesUrl,
          ),
        },
      })
      await signIn(await people.owner.client(), abort)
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

      const ask = async (text: string, answer: "allow" | "deny"): Promise<string> => {
        const before = new Set(
          (await client.conversation.read(chat)).messages.map((each) => each.executionId),
        )
        const switches = cloud.switches.length
        const field = page.getByRole("textbox", { name: "Message" }).first()
        await field.fill(text)
        await page.getByRole("button", { name: "Send" }).first().click()
        await waitFor(
          async () => (await client.conversation.read(chat)).permissions?.length ?? 0,
          (open) => open === 1,
          abort,
          "the publish card to open",
        )
        assert.equal(
          cloud.switches.length,
          switches,
          "nothing goes live before the answer",
        )
        await answerReviewCard(client, page, chat, answer, abort)
        const settled = await waitFor(
          () => client.conversation.read(chat),
          (view) =>
            view.messages.some(
              (each) => !before.has(each.executionId) && each.status === "completed",
            ),
          abort,
          `the turn "${text}" to complete`,
        )
        return settled.messages
          .filter((each) => !before.has(each.executionId))
          .flatMap((each) => each.parts ?? [])
          .map((part) => part.text ?? "")
          .join("")
      }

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
      assert.ok(said.includes(`Address: ${address} version 1`), `the agent said ${said}`)
      const [made, ...others] = cloud.pages()
      assert.ok(made)
      assert.deepEqual(others, [], "one artifact has one page")
      assert.equal(made.url, address)
      assert.equal(cloud.switches.length, 1, "a lost answer does not publish twice")
      assert.equal(cloud.served(made.page, "index.html"), FIRST)

      const artifact = (await client.conversation.read(chat)).artifacts?.find(
        (each) => each.name === "trip.html",
      )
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
