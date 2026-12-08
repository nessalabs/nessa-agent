import { css } from "../lib/selectors.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { chooseLayout, openProjectTasksList } from "../lib/stress-shared/issues.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "issueBoards",
  default: 1,
  what: "times the Issues layout is chosen in Settings, a new task is opened on a project's board, moved from Todo to Backlog, opened, given two sub-tasks on the gateway whose rows and done tally follow the feed in the peek, and the window goes back to three columns",
  shuffled: 400,
}

export default async function issueBoardStep(run, step, failures) {
  const page = run.page
  const choose = (label) => chooseLayout(page, label)
  await choose("Issues")
  await page
    .locator(".issues-side [data-row]", { hasText: "Tasks" })
    .first()
    .click({ timeout: 15_000 })
  await page.locator(".issues-view[data-scope='all']").waitFor({ timeout: 15_000 })
  const board = () =>
    page.evaluate(() => {
      const view = document.querySelector(".issues-view")
      return {
        phase: view?.getAttribute("data-phase") ?? null,
        ended: view?.getAttribute("data-ended") ?? null,
        notice: view?.querySelector("[data-notice]")?.textContent ?? null,
        noticeCode:
          view?.querySelector("[data-notice]")?.getAttribute("data-notice") ?? null,
        text: view?.textContent?.replace(/\s+/g, " ").slice(0, 200) ?? null,
      }
    })
  const live = await waitFor(async () => (await board()).phase === "live", 30_000)
  if (!live) {
    failures.push(`the Issues board never went live: ${JSON.stringify(await board())}`)
    return
  }
  await page.locator(css.issuesProjectRow).first().click()
  await page.locator(css.projectPage).waitFor({ timeout: 10_000 })
  await openProjectTasksList(page)
  await page
    .locator(`${css.projectPage} .issues-view[data-project]`)
    .waitFor({ timeout: 10_000 })
  const title = `Stress task ${step.index ?? 0} ${Date.now()}`
  await page.getByRole("button", { name: "New task", exact: true }).click()
  await page
    .getByRole("dialog")
    .locator("textarea")
    .fill(`${title}. Opened by the stress run.`)
  await page
    .getByRole("dialog")
    .getByRole("button", { name: "Create task", exact: true })
    .click()
  // The dialog picks the default agent, which starts a lead: the new issue is Working.
  const row = page.locator(".issues-list-row", { hasText: title })
  await row.waitFor({ timeout: 15_000 })
  const ring = () => row.locator(".issues-column-ring").getAttribute("data-status")
  if (!(await waitFor(async () => (await ring()) === "working", 15_000)))
    failures.push(`a new issue stood in ${await ring()}`)
  await page.getByRole("tab", { name: /^All/ }).click()
  await page.getByRole("button", { name: "Board", exact: true }).click()
  const card = page.locator(".issue-card", { hasText: title })
  await card.waitFor({ timeout: 15_000 })
  const column = async () =>
    card.evaluate((element) =>
      element.closest("[data-status]")?.getAttribute("data-status"),
    )
  if ((await column()) !== "working")
    failures.push(`a new card stood in ${await column()}`)
  await card.focus()
  await page.keyboard.press("Space")
  await page.keyboard.press("ArrowLeft")
  await page.keyboard.press("Space")
  await page
    .waitForFunction(
      (text) => {
        const found = [...document.querySelectorAll(".issue-card")].find((each) =>
          each.textContent?.includes(text),
        )
        return (
          found?.closest("[data-status]")?.getAttribute("data-status") === "todo" &&
          !found.querySelector("[data-pending]")
        )
      },
      title,
      { timeout: 15_000 },
    )
    .catch(() => failures.push("the moved issue did not settle in Todo"))
  await card.focus()
  await page.keyboard.press("Enter")
  await page.locator(".issues-page .issue-detail").waitFor({ timeout: 10_000 })
  await page.getByRole("button", { name: "Back to the tasks" }).click()
  await page.locator(".issues-board").waitFor({ timeout: 10_000 })
  await subIssueRows(run, title, failures)
  await choose("Three columns")
  await openStressConversation(page, run.main.id, run.main.title)
}

async function subIssueRows(run, title, failures) {
  const page = run.page
  const issues = run.client.issues
  const listed = await issues.list({ includeClosed: true })
  const parent = listed.issues.find((each) => each.title === title)
  if (!parent) {
    failures.push("the stress issue is not in issue.list")
    return
  }
  const made = async (suffix) => {
    const answer = await issues.create({
      projectId: parent.projectId,
      title: `${title} ${suffix}`,
      parent: parent.issueId,
    })
    return answer.issue ?? answer
  }
  const first = await made("part one")
  const second = await made("part two")
  await issues.setStatus({
    issue: first.issueId,
    version: first.version,
    action: "close",
  })
  const card = page
    .locator(".issue-card")
    .filter({ has: page.getByText(title, { exact: true }) })
  await card.focus()
  await page.keyboard.press("Enter")
  const section = page.locator(".issues-page .issue-subs")
  await section.waitFor({ timeout: 10_000 })
  const reads = (done) =>
    page
      .waitForFunction(
        ({ done, parts }) => {
          const subs = document.querySelector(".issues-page .issue-subs")
          const count = subs?.querySelector(".issue-subs-count")?.textContent
          const rows = [...(subs?.querySelectorAll(".issue-sub") ?? [])].map((row) => [
            row.getAttribute("data-status"),
            row.querySelector(".issue-sub-title")?.textContent,
          ])
          const meter = subs
            ?.querySelector("[role='meter']")
            ?.getAttribute("aria-valuenow")
          return (
            count === `${done} of 2 done` &&
            meter === String(done * 50) &&
            rows.length === 2 &&
            parts.every((part) => rows.some(([, text]) => text?.endsWith(part)))
          )
        },
        { done, parts: ["part one", "part two"] },
        { timeout: 15_000 },
      )
      .then(
        () => true,
        () => false,
      )
  if (!(await reads(1))) {
    failures.push(
      `the page's sub-tasks read ${(await section.textContent())?.replace(/\s+/g, " ")}`,
    )
    return
  }
  const order = await section
    .locator(".issue-sub")
    .evaluateAll((rows) => rows.map((row) => row.getAttribute("data-status")))
  if (JSON.stringify(order) !== JSON.stringify(["todo", "done"]))
    failures.push(`sub-issue rows stood in ${JSON.stringify(order)}`)
  await issues.setStatus({
    issue: second.issueId,
    version: second.version,
    action: "close",
  })
  if (!(await reads(2)))
    failures.push(
      `after closing on the gateway the sub-issues read ${(await section.textContent())?.replace(/\s+/g, " ")}`,
    )
  await section.locator(".issue-sub", { hasText: "part one" }).click()
  await page
    .locator(".issues-page .issue-detail-title", { hasText: `${title} part one` })
    .first()
    .waitFor({ timeout: 10_000 })
    .catch(() => failures.push("a sub-task row did not open its sub-task"))
  await page.getByRole("button", { name: "Back to the tasks" }).click()
  await page.locator(".issues-board").waitFor({ timeout: 10_000 })
}
