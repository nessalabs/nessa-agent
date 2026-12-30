import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chooseLayout } from "../../issues/window/issues-view.ts"
import { artifactsNamed, openChat, runTurn } from "../artifacts.ts"
import { libraryRows } from "../library.ts"
import { frontName, openCard, openLibraryPlace } from "../pages/library-tabs.ts"
import { typeInDocument } from "../pages/live-doc.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

export default story(
  {
    rule: "LIVEUI-008",
    scenario: "title-while-typing",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.host",
      "agent.mock",
      "artifacts.listVersions",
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
      "publish an empty note",
      [writeFile("outputs/Untitled.md", "\n"), publish("outputs/Untitled.md")],
      "published",
      abort,
    )
    const window = await people.owner.window("chromium", { host: "desktop" })
    const { page } = window
    await chooseLayout(page, "Issues")
    await openLibraryPlace(page)
    await page.getByRole("tab", { name: "Artifacts" }).click()
    await openCard(page, "Untitled.md")
    const inFront = (title: string) =>
      waitFor(
        () => frontName(page),
        (shown) => shown === title,
        abort,
        `the open tab to be called ${title}`,
      )
    await inFront("Untitled")

    await typeInDocument(page, "Encryption test", abort)
    await inFront("Encryption test")
    const [saved] = await artifactsNamed(owner, chat, "Untitled.md")
    assert.equal(saved?.version, 1, "the title came before any version was saved")
    await page.keyboard.press("Enter")
    await page.keyboard.type("Keys stay here.")
    await inFront("Encryption test")

    await page.locator(".artifact-tab").waitFor()
    await page.keyboard.press("Escape")
    await openLibraryPlace(page)
    await waitFor(
      async () => (await libraryRows(owner)).rows[0]?.title,
      (title) => title === "Encryption test",
      abort,
      "the Library to show the same title once a version is saved",
    )
    assert.deepEqual(window.errors(), [])
  },
)
