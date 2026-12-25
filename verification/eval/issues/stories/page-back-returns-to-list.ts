import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import {
  WITH_WINDOW,
  card,
  openProjectTasks,
  ownerWindow,
  row,
  showBoard,
} from "../window/issues-view.ts"

export default story(
  {
    rule: "IBOARD-002",
    scenario: "page-back-returns-to-the-list",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people }) => {
    const projectId = await asApp(people, secondProject)
    await asApp(people, async (client) => {
      await client.issues.create({ projectId, title: "Opened by Enter" })
      await client.issues.create({
        projectId,
        title: "Opened by a click",
      })
    })
    const window = await ownerWindow(people)
    const page = window.page
    await openProjectTasks(page)
    const detail = page.locator(".issues-page .issue-detail-title")
    await row(page, "Opened by Enter").click()
    await detail.filter({ hasText: "Opened by Enter" }).waitFor({ timeout: 10_000 })
    await page.getByRole("button", { name: "Back to the tasks" }).click()
    await page.locator(".issues-list").waitFor({ timeout: 10_000 })
    await page.waitForFunction(() =>
      document.activeElement?.classList.contains("issues-list"),
    )
    await page.keyboard.press("j")
    const active = page.locator(".issues-list-row[data-active] .issue-title")
    await active.waitFor({ timeout: 10_000 })
    const chosen = (await active.textContent()) ?? ""
    assert.notEqual(chosen, "", "the active row has no title")
    await page.keyboard.press("Enter")
    await detail.filter({ hasText: chosen }).waitFor({ timeout: 10_000 })
    assert.equal(await detail.first().textContent(), chosen, "Enter opened another task")
    await page.getByRole("button", { name: "Back to the tasks" }).click()
    await page.locator(".issues-list").waitFor({ timeout: 10_000 })
    await showBoard(page)
    await card(page, "Opened by a click").click()
    await detail.filter({ hasText: "Opened by a click" }).waitFor({ timeout: 10_000 })
    await page.getByRole("button", { name: "Back to the tasks" }).click()
    await page.locator(".issues-board").waitFor({ timeout: 10_000 })
    assert.deepEqual(window.errors(), [])
  },
)
