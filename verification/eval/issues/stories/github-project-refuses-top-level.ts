import assert from "node:assert/strict"
import { story, waitFor } from "../../src/index.ts"
import { asApp, refusal } from "../client.ts"
import { FAKE_REPO, withFakeGithub } from "../fake-github.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, ownerWindow } from "../window/issues-view.ts"
import { openProject, openProjectTab } from "../window/projects.ts"
import { everyProject } from "../../src/client-steps.ts"

export default story(
  {
    rule: "IGH-001",
    scenario: "github-project-refuses-a-top-level-issue",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ world, people, abort }) => {
    await withFakeGithub(world, people, abort, async () => {
      const { projectId, name } = await asApp(people, async (client) => {
        const id = await secondProject(client)
        await client.calls.issues.setSource({
          projectId: id,
          source: { kind: "github", repository: FAKE_REPO.fullName },
        })
        await waitFor(
          () => client.calls.issues.getSource({ projectId: id }),
          (source) => source.sync.lastOutcome === "complete",
          abort,
          "GitHub project initial sync to complete",
        )
        const refused = await refusal(
          client.calls.issues
            .create({ projectId: id, title: "Refused top-level issue" })
            .then(({ issue }) => issue),
        )
        assert.equal(refused?.code, "issue_project_external")
        const listed = await everyProject(client)
        const channelName =
          listed.channels.find((each) => each.channelId === id)?.name ?? ""
        return { projectId: id, name: channelName }
      })

      const window = await ownerWindow(people)
      const page = window.page
      await openProject(page, name)
      await openProjectTab(page, "Tasks")
      await page
        .locator(
          `.project-page .issues-view[data-project="${projectId}"][data-phase="live"]`,
        )
        .waitFor({ timeout: 30_000 })
      const hasNewTask = await page.evaluate(() =>
        Array.from(document.querySelectorAll(".issues-view button")).some(
          (button) => button.textContent?.trim() === "New task",
        ),
      )
      assert.equal(hasNewTask, false, "GitHub project must not offer New task")
      assert.deepEqual(window.errors(), [])
    })
  },
)
