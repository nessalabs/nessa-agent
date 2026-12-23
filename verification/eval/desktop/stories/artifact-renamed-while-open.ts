import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chooseLayout } from "../../issues/window/issues-view.ts"
import { libraryRows } from "../library.ts"
import { menuItem } from "../pages/library-folders.ts"
import { frontName, openLibraryPlace } from "../pages/library-tabs.ts"

export default story(
  {
    rule: "ARTIFACT-023",
    scenario: "renamed-while-open",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.host",
      "agent.mock",
      "artifact.library",
    ],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const window = await people.owner.window("chromium", { host: "desktop" })
    const { page } = window
    const inFront = (name: string) =>
      waitFor(
        () => frontName(page),
        (shown) => shown === name,
        abort,
        `the open tab to be called ${name}`,
      )
    await chooseLayout(page, "Issues")
    await openLibraryPlace(page)
    await page.locator(".library-title").click({ button: "right" })
    await menuItem(page, "New artifact").click()
    await inFront("Untitled")

    const [made] = (await libraryRows(owner)).rows
    assert.ok(made)
    assert.equal(made.conversationId, undefined, "it is in no chat")
    const rename = (expectedName: string, name: string) =>
      owner.library.renameArtifact({
        requestId: randomUUID(),
        artifactId: made.artifactId,
        expectedName,
        name,
      })
    await rename("Untitled.md", "Lisbon.md")
    await inFront("Lisbon")
    await rename("Lisbon.md", "Porto.md")
    await inFront("Porto")
    assert.deepEqual(window.errors(), [])
  },
)
