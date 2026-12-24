import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { appWorld } from "../apps.ts"
import { saveStudySheetInWindow } from "../mounted-app.ts"
import { openLibrary } from "../pages/library.ts"

export default story(
  {
    rule: "PLUGIN-010",
    scenario: "artifact-by-app",
    needs: ["world.local", "world.window.chromium", "world.window.host", "records.read"],
    world: appWorld(),
  },
  async (context) => {
    const { owner, opened, sheet } = await saveStudySheetInWindow(context)
    const read = await owner.artifacts.get({
      conversationId: sheet.conversationId,
      artifactId: sheet.artifactId,
    })
    assert.deepEqual(
      read.artifact.source,
      { kind: "app", app: "student-workspace" },
      "PLUGIN-010: the artifact names the app",
    )
    assert.equal(read.artifact.actor.kind, "person")
    assert.equal(
      read.artifact.actor.person,
      owner.productSession.principalId,
      "PLUGIN-010: and the person it saved it for",
    )
    assert.equal(read.artifact.version, 1)
    assert.equal(
      sheet.app,
      "student-workspace",
      "PLUGIN-010: the Library row names the app",
    )
    await openLibrary(opened.page)
    await opened.page
      .locator(`[data-library-card="${sheet.name}"] .library-card-open`)
      .click()
    await opened.page
      .locator("[data-artifact-view]")
      .getByRole("heading", {
        name: "CS 220 Systems & Algorithms: study sheet",
        level: 1,
      })
      .waitFor({ timeout: 15_000 })
    assert.deepEqual(opened.errors(), [])
  },
)
