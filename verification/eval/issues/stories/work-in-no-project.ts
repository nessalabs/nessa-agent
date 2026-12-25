import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { everyProject } from "../../src/client-steps.ts"
import { openLibrary } from "../../desktop/pages/library.ts"
import { asApp, everyIssue } from "../client.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, openTasks, ownerWindow, row } from "../window/issues-view.ts"
import { ISSUES_PROJECT_ROW, PROJECT_CARD, PROJECTS_PLACE } from "../window/projects.ts"

const TITLE = "Renew the passport"
const PROJECT = "Garden"

export default story(
  {
    rule: "NOPROJECT-004",
    scenario: "a-task-in-no-project-and-no-such-project-listed",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people }) => {
    const before = await asApp(people, everyProject)
    assert.deepEqual(before.channels, [], "a new person has no project")

    const window = await ownerWindow(people)
    const page = window.page
    await openTasks(page)
    assert.equal(await page.locator(ISSUES_PROJECT_ROW).count(), 0)

    await page.getByRole("button", { name: "New task", exact: true }).click()
    const dialog = page.getByRole("dialog", { name: "New task" })
    await dialog.locator("textarea").fill(TITLE)
    const project = dialog.getByLabel("Project")
    assert.deepEqual(await project.locator("option").allInnerTexts(), ["No project"])
    await dialog.getByLabel("Hand to").selectOption({ label: "Nobody yet" })
    await dialog.getByRole("button", { name: "Create task", exact: true }).click()
    await dialog.waitFor({ state: "detached", timeout: 15_000 })
    await row(page, TITLE).click({ timeout: 15_000 })
    await page
      .locator(".issues-page .issue-detail-title", { hasText: TITLE })
      .waitFor({ timeout: 15_000 })

    const made = await asApp(people, async (client) =>
      (await everyIssue(client)).find((each) => each.title === TITLE),
    )
    assert.equal(made?.projectId, "default", "the task is in no project")

    await asApp(people, (client) => secondProject(client, PROJECT))
    await page.reload()
    await page.locator(PROJECTS_PLACE).click({ timeout: 15_000 })
    await page.locator(PROJECT_CARD, { hasText: PROJECT }).waitFor({ timeout: 15_000 })
    assert.equal(await page.locator(PROJECT_CARD).count(), 1)
    const listed = await page.locator(ISSUES_PROJECT_ROW).allInnerTexts()
    assert.deepEqual(
      listed.map((name) => name.trim().split("\n").at(-1)),
      [PROJECT],
      "the sidebar lists no project nobody made",
    )

    await openLibrary(page)
    await page.getByRole("tab", { name: "Projects", exact: true }).click()
    await page.locator("[data-library-folders]").waitFor({ timeout: 15_000 })
    assert.deepEqual(
      await page
        .locator("[data-library-folder]")
        .evaluateAll((all) =>
          all.map((each) => each.getAttribute("data-library-folder")),
        ),
      [PROJECT],
      "the Library has a folder for the made project alone",
    )
    assert.deepEqual(window.errors(), [])
  },
)
