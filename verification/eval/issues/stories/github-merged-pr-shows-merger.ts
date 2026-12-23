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
    scenario: "merged-pull-request-shows-who-merged-it",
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
        const synced = await client.calls.issues.list({ projectId: id })
        const merged = synced.issues.find(
          (each) => each.title === "Declare two gateways the same person",
        )
        assert.ok(merged, "synced GitHub issue #2 exists before closing")
        await client.calls.issues.setStatus({
          issue: merged.issueId,
          version: merged.version,
          action: "close",
        })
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

      await page.getByRole("tab", { name: /^Done/ }).click()
      await row(page, "Declare two gateways the same person").waitFor({ timeout: 15_000 })
      await row(page, "Declare two gateways the same person").click()
      await page.locator(".issues-page .issue-detail").waitFor({ timeout: 10_000 })
      const chip = page.locator(".issues-page .issue-git-chip")
      await chip.locator("svg[data-mark]").waitFor({ timeout: 15_000 })
      await chip.click()
      await page
        .locator(".issues-gsheet .issue-git-pull")
        .first()
        .waitFor({ timeout: 10_000 })

      const body = await page.locator(".issues-gsheet .issue-git-body").innerText()
      assert.ok(body.includes("Merged"), `merged sheet reads ${JSON.stringify(body)}`)
      assert.ok(
        body.includes("Claude"),
        `merged sheet misses merger: ${JSON.stringify(body)}`,
      )
      assert.equal(
        await page.locator(".issues-gsheet .issue-git-checks").count(),
        0,
        "a merged pull request must show no checks",
      )
      await page.keyboard.press("Escape")
      await page.locator(".issues-gsheet").waitFor({ state: "detached", timeout: 5_000 })
      assert.deepEqual(window.errors(), [])
    })
  },
)
