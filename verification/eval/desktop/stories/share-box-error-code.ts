import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openArtifactInWindow, openChat, runTurn } from "../artifacts.ts"
import { startPagesCloud } from "../pages-cloud.ts"
import { pressInBox, shareBox, signInToPages } from "../pages/share-box.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

const TRIP = "<!doctype html><title>Trip</title><p>Day one</p>\n"

export default story(
  {
    rule: "DEVRUN-008",
    scenario: "the-code-in-the-box-finds-the-failure",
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
      const { page } = await people.owner.window("chromium")
      page.setDefaultTimeout(20_000)
      await openArtifactInWindow(page, chat, "trip.html", abort)
      await page.locator('[data-artifact-view] [data-artifact-action="publish"]').click()
      await shareBox(page).getByRole("textbox", { name: "Address" }).waitFor()
      cloud.goDown(true)
      await pressInBox(page, "Publish")

      const code = shareBox(page).locator(".publish-error-code code")
      const shown = await code.first().innerText()
      assert.match(shown, /^[0-9A-HJKMNP-TV-Z]{4}(-[0-9A-HJKMNP-TV-Z]{4}){2}$/)
      const run = shown.replaceAll("-", "")
      assert.ok(cloud.runsWhileDown.includes(run), "our cloud was asked under this code")
      const path = join(world.server.namespace, "logs", "runs.log")
      await waitFor(
        () => readFileSync(path, "utf8").trimEnd().split("\n"),
        (lines) =>
          lines
            .map((line) => JSON.parse(line) as { run: string; event: string })
            .some((line) => line.run === run && line.event === "failed"),
        abort,
        "the failure to be in this computer's records under the code",
      )

      cloud.goDown(false)
      await pressInBox(page, "Try again")
      await shareBox(page).getByText("Version 1 is live.", { exact: true }).waitFor()
      assert.equal(cloud.pages().length, 1)
      assert.equal(await code.count(), 0, "an answer takes the code away")
    } finally {
      await cloud.close()
    }
  },
)
