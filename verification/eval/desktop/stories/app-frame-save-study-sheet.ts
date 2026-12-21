import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { appWorld } from "../apps.ts"
import { saveStudySheetInWindow } from "../mounted-app.ts"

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
    assert.deepEqual(opened.errors(), [])
  },
)
