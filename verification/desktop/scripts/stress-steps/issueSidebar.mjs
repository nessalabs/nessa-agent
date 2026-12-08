import { css } from "../lib/selectors.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { chooseLayout, openProjectTasksList } from "../lib/stress-shared/issues.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "issueSidebars",
  default: 1,
  what: "times the Issues layout's sidebar opens on Tasks with no Agents row, counts a task made in a project's Tasks tab in Tasks and in its project from the owner-wide feed, opens the task's page from Tasks, and goes back to the project on the tab it left in front",
  shuffled: 440,
}

export default async function issueSidebarStep(run, step, failures) {
  const page = run.page
  await chooseLayout(page, "Issues")
  const side = page.locator(".issues-side")
  await side.waitFor({ timeout: 15_000 })
  const counts = () =>
    side.evaluate((element) =>
      Object.fromEntries(
        [...element.querySelectorAll("[data-row]")].map((row) => {
          const label = row.getAttribute("aria-label") ?? ""
          const [name, rest] = label.split(", ")
          return [name, rest ? Number.parseInt(rest, 10) : 0]
        }),
      ),
    )
  const current = () =>
    side.evaluate(
      (element) =>
        element.querySelector('[aria-current="page"]')?.getAttribute("aria-label") ??
        null,
    )
  const back = async () => {
    await chooseLayout(page, "Three columns")
    await openStressConversation(page, run.main.id, run.main.title)
  }
  await side.locator("[data-row]", { hasText: "Tasks" }).first().click()
  await page.locator(".issues-view[data-scope='all']").waitFor({ timeout: 15_000 })
  if (!(await current())?.startsWith("Tasks"))
    failures.push(`the Tasks row is not current after choosing it: ${await current()}`)
  const counted = await waitFor(async () => {
    const read = await counts()
    return Number.isFinite(read.Tasks) && "Tasks" in read ? read : null
  }, 30_000)
  if (!counted) {
    failures.push(`the Issues sidebar never counted: ${JSON.stringify(await counts())}`)
    await back()
    return
  }
  if ("Agents" in counted) failures.push("the Issues sidebar still has an Agents row")
  const projectRow = page.locator(css.issuesProjectRow).first()
  const project = ((await projectRow.getAttribute("aria-label")) ?? "").split(", ")[0]
  await projectRow.click()
  await page.locator(css.projectPage).waitFor({ timeout: 10_000 })
  if (!(await current())?.startsWith(project))
    failures.push(`the project row is not current after choosing it: ${await current()}`)
  await openProjectTasksList(page)
  await page
    .locator(`${css.projectPage} .issues-view[data-project]`)
    .waitFor({ timeout: 10_000 })
  const title = `Sidebar task ${step.index ?? 0} ${Date.now()}`
  await page.getByRole("button", { name: "New task", exact: true }).click()
  await page
    .getByRole("dialog")
    .locator("textarea")
    .fill(`${title}. Counted by the stress run.`)
  await page
    .getByRole("dialog")
    .getByRole("button", { name: "Create task", exact: true })
    .click()
  const moved = await waitFor(async () => {
    const read = await counts()
    return read.Tasks === counted.Tasks + 1 &&
      read[project] === (counted[project] ?? 0) + 1
      ? read
      : null
  }, 15_000)
  if (!moved)
    failures.push(
      `the sidebar did not count the new task: ${JSON.stringify(counted)} then ${JSON.stringify(await counts())}`,
    )
  await side.locator("[data-row]", { hasText: "Tasks" }).first().click()
  await page.locator(".issues-view[data-scope='all']").waitFor({ timeout: 10_000 })
  if (!(await current())?.startsWith("Tasks"))
    failures.push(`Tasks is not the current row: ${await current()}`)
  const row = page.locator(".issues-list-row", { hasText: title })
  await row.waitFor({ timeout: 15_000 })
  await row.click()
  await page.locator(".issues-page .issue-detail").waitFor({ timeout: 10_000 })
  if (!(await current())?.startsWith("Tasks"))
    failures.push(`a task opened from Tasks left the Tasks row: ${await current()}`)
  await page.getByRole("button", { name: "Back to the tasks" }).click()
  await page.locator(".issues-view[data-scope='all']").waitFor({ timeout: 10_000 })
  await projectRow.click()
  await page.locator(css.projectPage).waitFor({ timeout: 10_000 })
  if (!(await current())?.startsWith(project))
    failures.push(`the project row is not current after choosing it: ${await current()}`)
  const front = await page
    .locator(`${css.projectTab}[aria-selected="true"]`)
    .getAttribute("data-tab")
    .catch(() => null)
  if (front !== "tasks")
    failures.push(`back on the project ${front} is in front, not its Tasks tab`)
  await back()
}
