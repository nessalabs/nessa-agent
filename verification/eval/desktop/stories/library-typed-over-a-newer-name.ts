import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { libraryRows } from "../library.ts"
import { card, menuItem, nameField, tile } from "../pages/library-folders.ts"
import { openLibrary } from "../pages/library.ts"

export default story(
  {
    rule: "FOLDER-005",
    scenario: "stale-name",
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
    const { folder } = await owner.calls.artifacts.createFolder(
      { name: "Trips", place: {} },
      { requestId: randomUUID() },
    )
    const { artifactId } = await owner.calls.artifacts.createBlank(
      { name: "plan.md", place: {} },
      { requestId: randomUUID() },
    )
    const { page } = await people.owner.window("chromium", { host: "desktop" })
    const lookAgain = () => page.evaluate(() => window.dispatchEvent(new Event("focus")))
    await openLibrary(page)
    await page.getByRole("tab", { name: "Artifacts" }).click()

    await card(page, "plan.md").click({ button: "right" })
    await menuItem(page, "Rename").click()
    const name = page.getByRole("textbox", { name: "Name" })
    await name.fill("Mine")
    await owner.calls.artifacts.rename(
      { artifactId, expectedName: "plan.md", name: "theirs.md" },
      { requestId: randomUUID() },
    )
    await owner.calls.artifacts.move(
      { artifactId, place: { folderId: folder.folderId } },
      { requestId: randomUUID() },
    )
    await lookAgain()
    await card(page, "plan.md").waitFor({ state: "detached" })
    await name.press("Enter")
    await page.getByText("Couldn’t rename the artifact").waitFor()
    await waitFor(
      () =>
        page.evaluate(() => document.activeElement?.closest(".library-page") !== null),
      (inside) => inside,
      abort,
      "focus to stay in the Library",
    )

    await tile(page, "Trips").focus()
    await page.keyboard.press("F2")
    await nameField(page).fill("Mine")
    await owner.calls.artifacts.renameFolder(
      { folderId: folder.folderId, expectedName: "Trips", name: "Theirs" },
      { requestId: randomUUID() },
    )
    await owner.calls.artifacts.createFolder(
      { name: "Later", place: {} },
      { requestId: randomUUID() },
    )
    await lookAgain()
    await tile(page, "Later").waitFor()
    await nameField(page).press("Enter")
    await page.getByText("Couldn’t rename the folder").waitFor()

    const { rows } = await libraryRows(owner)
    assert.deepEqual(
      rows.map((row) => row.name),
      ["theirs.md"],
    )
    const { folders } = await owner.calls.artifacts.listFolders()
    assert.deepEqual(folders.map((each) => each.name).sort(), ["Later", "Theirs"])
  },
)
