import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { artifactsNamed, openArtifactInWindow, openChat, runTurn } from "../artifacts.ts"
import { startPagesCloud } from "../pages-cloud.ts"
import { pressInBox, shareBox, signInToPages } from "../pages/share-box.ts"
import { end, publish, say, writeFile } from "../steps/artifacts.ts"

const TRIP = "<!doctype html><title>Trip</title><p>one</p>\n"

export default story(
  {
    rule: "BUILDUI-002",
    scenario: "merge-through-the-running-gateway",
    needs: [
      "world.local",
      "world.window.chromium",
      "agent.mock",
      "artifact.window",
      "artifact.versions",
    ],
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
      const agent = world.agent("codex")
      const chat = await openChat(owner)
      const newest = async () => {
        const [made] = await artifactsNamed(owner, chat, "trip.html")
        assert.ok(made, "the chat keeps the app")
        return made
      }
      await runTurn(
        owner,
        agent,
        chat,
        "make the trip page",
        [writeFile("trip.html", TRIP), publish("trip.html")],
        "made",
        abort,
      )
      const { page, errors } = await people.owner.window("chromium")
      page.setDefaultTimeout(30_000)
      const box = shareBox(page)
      const shows = (words: string) => box.getByText(words, { exact: true }).waitFor()
      await openArtifactInWindow(page, chat, "trip.html", abort)
      const share = page
        .locator("[data-artifact-view]")
        .locator('[data-artifact-action="publish"]')
      await share.click()
      await box.getByRole("textbox", { name: "Address" }).waitFor()
      await pressInBox(page, "Publish")
      await shows("Version 1 is live.")
      await page.keyboard.press("Escape")
      await box.waitFor({ state: "detached" })
      const [made] = cloud.pages()
      assert.ok(made)

      const live = [TRIP]
      const mergeAfterMaya = async (theirs: string, my: string, thinks: number) => {
        const before = live.at(-1) ?? ""
        const day = (text: string) => before.replace("</p>", `, ${text}</p>`)
        cloud.publishAs("Maya", made.page, day(theirs))
        const { artifactId, version } = await newest()
        const save = (text: string, baseVersion: number) => [
          writeFile("trip.html", text),
          publish("trip.html", { artifactId, baseVersion, replace: true }),
        ]
        await runTurn(
          owner,
          agent,
          chat,
          `add ${my}`,
          save(day(my), version),
          `added ${my}`,
          abort,
        )

        await share.click()
        await pressInBox(page, "Merge…")
        await shows("Maya published first")
        assert.equal(await box.getByRole("button", { name: /^Publish/ }).count(), 0)
        const both = day(`${theirs}, ${my}`)
        await agent.queueTurn({
          steps: [
            ...(thinks === 0 ? [] : [{ do: "pause", ms: thinks }]),
            ...save(both, version + 2),
            say("both are in"),
            end,
          ],
        })
        await pressInBox(page, "Merge with agent")
        if (thinks > 0)
          await box.getByRole("button", { name: "Merging…", exact: true }).waitFor()
        await shows("Both changes are in")
        const merged = await newest()
        assert.equal(merged.version, version + 3, "theirs is taken in, then both")
        assert.equal(
          cloud.served(made.page, "index.html"),
          day(theirs),
          "merging publishes nothing",
        )
        await pressInBox(page, `Publish version ${merged.version}`)
        await shows(`Version ${merged.version} is live.`)
        await waitFor(
          () => cloud.served(made.page, "index.html"),
          (served) => served === both,
          abort,
          "both changes to be what people see",
        )
        live.push(day(theirs), both)
        await page.keyboard.press("Escape")
        await box.waitFor({ state: "detached" })
      }
      await mergeAfterMaya("Maya's", "mine", 4_000)
      await mergeAfterMaya("Maya's second", "my second", 0)

      const { messages } = await owner.calls.sessions.get({ conversationId: chat })
      const asked = messages.filter(({ userText }) =>
        userText?.includes("Please put both changes together"),
      )
      assert.equal(asked.length, 2, "the agent is asked once for each merge")
      assert.deepEqual(cloud.wentLive(made.page), live)
      assert.deepEqual(errors(), [])
    } finally {
      await cloud.close()
    }
  },
)
