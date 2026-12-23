import assert from "node:assert/strict"
import { story, waitFor } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { FAKE_REPO, withFakeGithub } from "../fake-github.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, ownerWindow } from "../window/issues-view.ts"
import { ISSUES_PROJECT_ROW, openProject, openProjectTab } from "../window/projects.ts"
import { everyProject } from "../../src/client-steps.ts"

export default story(
  {
    rule: "IGH-003",
    scenario: "switch-to-github-shows-synced",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ world, people, abort }) => {
    await withFakeGithub(world, people, abort, async () => {
      const { projectId, name } = await asApp(people, async (client) => {
        const id = await secondProject(client)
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

      await page
        .locator(ISSUES_PROJECT_ROW, { has: page.getByText(name, { exact: true }) })
        .first()
        .hover()
      const openSettings = page.locator(`[data-channel-settings-open="${projectId}"]`)
      await openSettings.click()
      const dialog = page.locator("[data-channel-settings]")
      await dialog.waitFor({ state: "visible", timeout: 10_000 })
      await dialog.locator('[data-channel-settings-tab="general"]').click()
      const setting = dialog.locator("[data-channel-issues]")
      await page.waitForFunction(
        () =>
          document
            .querySelector("[data-channel-issues]")
            ?.getAttribute("data-issue-source") === "nessa",
        undefined,
        { timeout: 10_000 },
      )
      await setting.locator("[data-choice-trigger]").click()
      await page
        .getByRole("menuitemradio", { name: new RegExp(FAKE_REPO.fullName) })
        .click()
      const switched = await waitFor(
        () =>
          page.evaluate(() => {
            const node = document.querySelector("[data-channel-issues]")
            return {
              source: node?.getAttribute("data-issue-source") ?? null,
              busy: node?.getAttribute("aria-busy") ?? null,
              alert: node?.querySelector('[role="alert"]')?.textContent?.trim() ?? null,
              dialogOpen: document.querySelector("[data-channel-settings]") !== null,
            }
          }),
        (seen) => {
          if (seen.alert) throw new Error(`issue source switch refused: ${seen.alert}`)
          return seen.source === "github" || (!seen.dialogOpen && !seen.alert)
        },
        AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
        "channel issue source to switch to github",
      )
      if (switched.dialogOpen) {
        await dialog.getByRole("button", { name: "Close" }).click()
        await dialog.waitFor({ state: "hidden", timeout: 10_000 })
      }

      await page.waitForFunction(
        () =>
          !Array.from(document.querySelectorAll(".issues-view button")).some(
            (button) => button.textContent?.trim() === "New task",
          ),
        undefined,
        { timeout: 15_000 },
      )
      await page
        .locator(".issues-list-row", { hasText: "Apply app ownership and grants" })
        .first()
        .waitFor({ timeout: 20_000 })
      assert.deepEqual(window.errors(), [])
    })
  },
)
