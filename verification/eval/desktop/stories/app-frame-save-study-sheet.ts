import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story, waitFor } from "../../src/index.ts"
import { appWorld } from "../apps.ts"
import { libraryRows } from "../library.ts"
import { loadStudentWorkspacePackage } from "../mounted-app.ts"
import { chooseFilter, openLibrary, waitForCards } from "../pages/library.ts"

export default story(
  {
    rule: "PLUGIN-010",
    scenario: "artifact-by-app",
    needs: ["world.local", "world.window.chromium", "world.window.host", "records.read"],
    world: appWorld(),
  },
  async ({ people, abort }) => {
    const owner = await people.owner.client()
    const pkg = await loadStudentWorkspacePackage()
    const review = await owner.apps.review(pkg)
    assert.deepEqual(review.requestedCapabilities, ["artifacts", "issues", "tabs"])
    await owner.apps.install(pkg, review.digest, `eval-${randomUUID()}`)
    await owner.apps.setMounted("student-workspace", true, `eval-${randomUUID()}`)
    const own = (await owner.apps.installed()).find(
      (app) => app.appId === "student-workspace",
    )?.setup?.projectId
    assert.ok(own, "setup made the app's own project")

    const opened = await people.owner.window("chromium", { host: "desktop" })
    const { page } = opened
    await page
      .locator(".sidebar-mounted-app")
      .filter({ hasText: "Student workspace" })
      .click()
    const app = page
      .frameLocator('iframe[data-mounted-app-frame="student-workspace"]')
      .frameLocator("iframe")
    await app
      .getByRole("button", { name: /Systems & Algorithms/ })
      .first()
      .click()
    await app.getByRole("heading", { name: "Systems & Algorithms" }).waitFor()
    await app.getByRole("button", { name: "Save as study sheet" }).click()
    await app.getByRole("status").filter({ hasText: "Saved." }).waitFor()

    const listed = await waitFor(
      () => libraryRows(owner, { channelId: own }),
      (found) => found.rows.length === 1,
      abort,
      "PLUGIN-003 save-study-sheet-without-asking: one artifact in the app's own project, nothing asked",
    )
    const [sheet] = listed.rows
    assert.ok(sheet)
    assert.match(sheet.name, /study sheet\.md$/)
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

    await openLibrary(page)
    await chooseFilter(page, "app", "Student workspace")
    await waitForCards(
      page,
      [sheet.name],
      abort,
      "PLUGIN-010 library-filters-by-app: the Library lists the sheet under the app's name",
    )
    assert.deepEqual(opened.errors(), [])
  },
)
