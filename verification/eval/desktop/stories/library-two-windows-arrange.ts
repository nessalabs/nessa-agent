import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"
import { refusal } from "../conversations.ts"
import { libraryRows } from "../library.ts"
import { card, tile } from "../pages/library-folders.ts"
import { openLibrary } from "../pages/library.ts"
import { sameAsk } from "../../src/client-steps.ts"

const LOOKS_AGAIN_MS = 45_000

export default story(
  {
    rule: "FOLDER-003",
    scenario: "two-windows-end-the-same",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.host",
      "agent.mock",
      "artifact.library",
    ],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people }) => {
    const owner = await people.owner.app()
    const requestId = () => randomUUID()
    const make = async (name: string, place = {}) =>
      (
        await owner.calls.artifacts.createFolder(
          { name, place },
          { requestId: requestId() },
        )
      ).folder
    const outer = await make("Outer")
    const inner = await make("Inner", { folderId: outer.folderId })
    const loop = {
      requestId: requestId(),
      folderId: outer.folderId,
      place: { folderId: inner.folderId },
    }
    assert.equal(
      await refusal(owner.calls.artifacts.moveFolder(...sameAsk(loop))),
      "folder_cycle",
    )
    assert.equal(
      await refusal(
        owner.calls.artifacts.moveFolder(
          { ...loop, place: { folderId: outer.folderId } },
          { requestId: requestId() },
        ),
      ),
      "folder_cycle",
      "nor directly into itself",
    )

    const made = { requestId: requestId(), name: "plan.md", place: {} }
    const { artifactId } = await owner.calls.artifacts.createBlank(...sameAsk(made))
    assert.equal(
      (await owner.calls.artifacts.createBlank(...sameAsk(made))).artifactId,
      artifactId,
      "the same press makes one artifact",
    )
    const first = await people.owner.window("chromium", { host: "desktop" })
    const second = await people.owner.window("chromium", { host: "desktop" })
    const windows = [first.page, second.page]
    for (const page of windows) {
      await openLibrary(page)
      await page.getByRole("tab", { name: "Artifacts" }).click()
      await card(page, "plan.md").waitFor()
      await tile(page, "Inner").waitFor()
    }

    await Promise.all(
      [outer, inner].map(({ folderId }) =>
        owner.calls.artifacts.move(
          { artifactId, place: { folderId } },
          { requestId: requestId() },
        ),
      ),
    )
    const { rows } = await libraryRows(owner)
    const held = rows.find((row) => row.artifactId === artifactId)?.place?.folderId
    const holder = held === outer.folderId ? "Outer" : "Inner"
    assert.ok(held === outer.folderId || held === inner.folderId)
    for (const page of windows) {
      await card(page, "plan.md").waitFor({ state: "detached", timeout: LOOKS_AGAIN_MS })
      await tile(page, holder).click()
      await card(page, "plan.md").waitFor()
    }

    await owner.calls.artifacts.deleteFolder(
      { folderId: outer.folderId },
      { requestId: requestId() },
    )
    const kept = (await libraryRows(owner)).rows.map((row) => row.artifactId)
    assert.deepEqual(kept, [artifactId], "a deleted folder deletes no artifact")
    const { folders } = await owner.calls.artifacts.listFolders()
    assert.deepEqual(
      folders.map(({ name, place }) => ({ name, place })),
      [{ name: "Inner", place: {} }],
    )
  },
)
