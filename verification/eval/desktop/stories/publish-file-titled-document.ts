import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { artifactsNamed, openArtifactInWindow, openChat, runTurn } from "../artifacts.ts"
import { publishAs, writeFile } from "../steps/artifacts.ts"

const TITLE = "Lupin Plant Overview"
const TEXT = "# Lupin (Lupinus)\n\nLupin is a flowering plant in the pea family.\n"

export default story(
  {
    rule: "PUBLISH-003",
    scenario: "titled-markdown-opens-as-document",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.webkit",
      "agent.mock",
      "artifact.window",
    ],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const chat = await openChat(owner)
    await runTurn(
      owner,
      world.agent("codex"),
      chat,
      "publish the lupin doc",
      [writeFile("lupin.md", TEXT), publishAs("lupin.md", TITLE)],
      "published",
      abort,
    )
    const [published] = await artifactsNamed(owner, chat, TITLE)
    assert.ok(published, `${TITLE} is listed`)
    assert.equal(
      published.mediaType,
      "text/markdown",
      "a title without an extension keeps the media type of the file it names",
    )

    for (const engine of ["chromium", "webkit"] as const) {
      const window = await people.owner.window(engine)
      const page = window.page
      await openArtifactInWindow(page, chat, TITLE, abort)
      const view = page.locator("[data-artifact-view]")
      await waitFor(
        () => view.locator('[data-artifact-mode][data-artifact-kind="document"]').count(),
        (count) => count > 0,
        abort,
        `${engine}: ${TITLE} to open as a document`,
      )
      await waitFor(
        () => view.getByText("Lupin is a flowering plant in the pea family.").count(),
        (count) => count > 0,
        abort,
        `${engine}: ${TITLE} to show its text`,
      )
      assert.deepEqual(window.errors(), [], `${engine}: the window logged no errors`)
    }
  },
)
