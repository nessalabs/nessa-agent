import assert from "node:assert/strict"
import { story, waitFor } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { FAKE_REPO, withFakeGithub } from "../fake-github.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, ownerWindow, row } from "../window/issues-view.ts"
import { openProject, openProjectTab } from "../window/projects.ts"
import { everyProject } from "../../src/client-steps.ts"

export default story(
  {
    rule: "IGH-004",
    scenario: "chip-opens-the-sheet-of-linked-work",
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
          "GitHub project sync to complete",
        )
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

      await row(page, "Apply app ownership and grants").waitFor({ timeout: 15_000 })
      await row(page, "Apply app ownership and grants").click()
      await page.locator(".issues-page .issue-detail").waitFor({ timeout: 10_000 })
      const chip = page.locator(".issues-page .issue-git-chip")
      await chip.locator("svg[data-mark]").waitFor({ timeout: 15_000 })
      const chipText = await chip.innerText()
      assert.match(chipText, /#3/, `chip reads ${JSON.stringify(chipText)}`)
      assert.match(
        chipText,
        /\+\d+/,
        `chip shows no extra count: ${JSON.stringify(chipText)}`,
      )

      await chip.click()
      await page
        .locator(".issues-gsheet .issue-git-pull")
        .first()
        .waitFor({ timeout: 10_000 })
      const pulls = await page.locator(".issues-gsheet .issue-git-pull").allInnerTexts()
      assert.ok(
        pulls.some((text) => text.includes("Fix the export menu on Safari")),
        `sheet pulls missing PR #3: ${JSON.stringify(pulls)}`,
      )
      const linkedIssues = await page
        .locator(".issues-gsheet .issue-git-issues li")
        .allInnerTexts()
      assert.ok(
        linkedIssues.some((text) => text.includes("#1")),
        `sheet linked issues missing #1: ${JSON.stringify(linkedIssues)}`,
      )

      await page.keyboard.press("Escape")
      await page.locator(".issues-gsheet").waitFor({ state: "detached", timeout: 5_000 })
      await page.waitForFunction(
        () => document.activeElement?.classList.contains("issue-git-chip") ?? false,
        undefined,
        { timeout: 3_000 },
      )
      assert.deepEqual(window.errors(), [])
    })
  },
)
