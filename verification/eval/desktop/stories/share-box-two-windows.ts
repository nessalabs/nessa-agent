import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openArtifactInWindow, openChat, runTurn } from "../artifacts.ts"
import { startPagesCloud } from "../pages-cloud.ts"
import { pressInBox, shareBox, signInToPages } from "../pages/share-box.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

const TRIP = "<!doctype html><title>Trip</title><p>Day one</p>\n"

export default story(
  {
    rule: "PAGEUI-005",
    scenario: "two-windows-on-one-page",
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
      const one = await people.owner.window("chromium")
      const two = await people.owner.window("chromium")
      const windows = [one.page, two.page]
      for (const page of windows) {
        page.setDefaultTimeout(20_000)
        await openArtifactInWindow(page, chat, "trip.html", abort)
        await page.locator('[data-artifact-action="publish"]').click()
        await shareBox(page).getByRole("textbox", { name: "Address" }).waitFor()
      }
      const live = (page: Page) =>
        shareBox(page).getByText("Version 1 is live.", { exact: true }).waitFor()

      await shareBox(two.page).getByRole("textbox", { name: "Address" }).fill("our-trip")
      await pressInBox(one.page, "Publish")
      await live(one.page)
      await pressInBox(two.page, "Publish")
      await live(two.page)
      await shareBox(two.page)
        .getByText("This changed a moment ago. Look at it and try again.")
        .waitFor()
      const [made, ...others] = cloud.pages()
      assert.ok(made?.url.startsWith("http://trip-eval-octo.localhost:"), made?.url)
      assert.deepEqual(others, [], "the second window makes no second page")

      for (const page of windows) {
        await pressInBox(page, "All settings")
        await page
          .locator("[data-page-settings]")
          .getByRole("button", { name: "Delete…" })
          .click()
        await shareBox(page).getByText("Delete trip.html?", { exact: true }).waitFor()
      }
      for (const page of [two.page, one.page]) {
        await pressInBox(page, "Delete")
        await waitFor(
          () => page.locator("[data-page-settings], .publish-dialog").count(),
          (left) => left === 0,
          abort,
          "the window to leave the deleted page",
        )
        assert.deepEqual(cloud.pages(), [])
      }
      assert.deepEqual([...one.errors(), ...two.errors()], [])
    } finally {
      await cloud.close()
    }
  },
)
