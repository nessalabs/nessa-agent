import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openArtifactInWindow, openChat, runTurn } from "../artifacts.ts"
import { startPagesCloud } from "../pages-cloud.ts"
import { pressInBox, shareBox, signInToPages } from "../pages/share-box.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

const TRIP = "<!doctype html><title>Trip</title><p>Day one</p>\n"

export default story(
  {
    rule: "PAGEUI-009",
    scenario: "person-publishes-through-the-gateway-once",
    needs: ["world.local", "world.window.chromium", "agent.mock", "artifact.window"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const cloud = await startPagesCloud(() => world.clock.wallNow())
    try {
      await world.server.restart({
        env: { NESSA_CLOUD_APP: cloud.writeConfig(world.server.directory) },
      })
      await signInToPages(await people.owner.client(), abort)
      const owner = await people.owner.app()
      const chat = await openChat(owner)
      await runTurn(
        owner,
        world.agent("codex"),
        chat,
        "make the trip page",
        [writeFile("trip.html", TRIP), publish("trip.html")],
        "published",
        abort,
      )
      const { page, errors } = await people.owner.window("chromium")
      await openArtifactInWindow(page, chat, "trip.html", abort)
      await page
        .locator("[data-artifact-view]")
        .getByRole("button", { name: "Publish", exact: true })
        .click()
      const address = shareBox(page).getByRole("textbox", { name: "Address" })
      await address.waitFor()
      assert.equal(await address.inputValue(), "trip")
      assert.deepEqual(cloud.pages(), [], "opening the box publishes nothing")

      cloud.loseNextSwitchAnswer()
      await pressInBox(page, "Publish")
      await waitFor(
        () => cloud.switches.length,
        (count) => count === 1,
        abort,
        "the page to go live",
      )
      const [made, ...others] = cloud.pages()
      assert.ok(made)
      assert.deepEqual(others, [], "one press makes one page")
      assert.ok(made.url.startsWith("http://trip-eval-octo.localhost:"), made.url)
      assert.equal(cloud.served(made.page, "index.html"), TRIP)
      const { pages } = await owner.pages.list()
      assert.deepEqual(
        pages.map(({ url, state, access }) => ({ url, state, access })),
        [{ url: made.url, state: "live", access: "public" }],
      )
      await shareBox(page)
        .getByText("Version 1 is live.", { exact: true })
        .waitFor()
        .catch(async (problem: unknown) => {
          throw new Error(await shareBox(page).innerText(), { cause: problem })
        })
      assert.equal(cloud.switches.length, 1, "a lost answer does not publish twice")
      assert.deepEqual(errors(), [])
    } finally {
      await cloud.close()
    }
  },
)
