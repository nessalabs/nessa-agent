import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chooseLayout } from "../../issues/window/issues-view.ts"
import { openChat, runTurn } from "../artifacts.ts"
import { libraryRows } from "../library.ts"
import { menuItem } from "../pages/library-folders.ts"
import {
  chatBeside,
  frontName,
  openCard,
  openLibraryPlace,
} from "../pages/library-tabs.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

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
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    await runTurn(
      owner,
      world.agent("codex"),
      await openChat(owner),
      "publish a plan",
      [writeFile("outputs/plan.md", "# Plan\n"), publish("outputs/plan.md")],
      "published",
      abort,
    )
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
    const rename = (artifactId: string, expectedName: string, name: string) =>
      owner.library.renameArtifact({
        requestId: randomUUID(),
        artifactId,
        expectedName,
        name,
      })
    const [published] = (await libraryRows(owner)).rows
    assert.ok(published?.conversationId)
    await openLibraryPlace(page)
    await openCard(page, "plan.md")
    await inFront("Plan")
    assert.equal(await chatBeside(page).count(), 0, "its chat is not shown")
    await rename(published.artifactId, "plan.md", "Madrid.md")
    await inFront("Madrid")

    await openLibraryPlace(page)
    await page.locator(".library-title").click({ button: "right" })
    await menuItem(page, "New artifact").click()
    await inFront("Untitled")

    const made = (await libraryRows(owner)).rows.find((row) => row.name === "Untitled.md")
    assert.ok(made)
    assert.equal(made.conversationId, undefined, "it is in no chat")
    await rename(made.artifactId, "Untitled.md", "Lisbon.md")
    await inFront("Lisbon")
    await rename(made.artifactId, "Lisbon.md", "Porto.md")
    await inFront("Porto")
    assert.deepEqual(window.errors(), [])
  },
)
