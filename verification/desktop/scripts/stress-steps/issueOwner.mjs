import { css } from "../lib/selectors.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { explain, issueCall } from "../lib/stress-shared.mjs"
import { chooseLayout, openProjectTasksList } from "../lib/stress-shared/issues.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "issueOwners",
  default: 1,
  what: "times the person opens two tasks from a project's New task dialog and the window shows each with its number, numbers counted per owner (stored as its kind and id): they only go up, each reads back by number, and the owner-wide issue.list holds both with the same numbers",
  after: 310,
}

/**
 * issueOwner: issues are keyed by their owner (organization, kind and id).
 * The person opens two tasks in the window. Each row shows a number, the
 * second higher than the first (other steps' issues may land between them).
 * The gateway agrees: each number reads back to the same issue through
 * issue.read, and the owner-wide issue.list (no project) holds both.
 */
export default async function issueOwnerStep(run, step, failures) {
  const page = run.page
  await chooseLayout(page, "Issues")
  await page.locator(".issues-side").waitFor({ timeout: 15_000 })
  await page.locator(css.issuesProjectRow).first().click()
  await page.locator(css.projectPage).waitFor({ timeout: 10_000 })
  await openProjectTasksList(page)
  await page
    .locator(`${css.projectPage} .issues-view[data-project]`)
    .waitFor({ timeout: 10_000 })
  const titles = [1, 2].map((n) => `Owner numbers r${step.index} s${run.knobs.seed} ${n}`)
  const shown = []
  for (const title of titles) {
    await page.getByRole("button", { name: "New task", exact: true }).click()
    await page.getByRole("dialog").locator("textarea").fill(title)
    await page
      .getByRole("dialog")
      .getByRole("button", { name: "Create task", exact: true })
      .click()
    const row = page.locator(".issues-list-row", { hasText: title })
    const number = await waitFor(async () => {
      if (!(await row.count())) return null
      const text = await row.first().locator(".issue-number").textContent()
      return /^\d+$/.test(text ?? "") ? Number(text) : null
    }, 15_000)
    if (!number) {
      failures.push(`the window never showed a numbered row for "${title}"`)
      break
    }
    shown.push({ title, number })
  }
  if (shown.length === 2 && !(shown[1].number > shown[0].number))
    failures.push(`task numbers did not go up per owner: ${JSON.stringify(shown)}`)
  await gatewayAgrees(run, shown, failures)
  await chooseLayout(page, "Three columns")
  await openStressConversation(page, run.main.id, run.main.title)
}

async function gatewayAgrees(run, shown, failures) {
  const found = new Map()
  let before
  try {
    for (let page = 0; page < 64 && found.size < shown.length; page += 1) {
      const listed = await issueCall(run, "issue.list", {
        includeClosed: true,
        ...(before ? { before } : {}),
      })
      for (const card of listed.issues)
        if (shown.some((each) => each.title === card.title)) found.set(card.title, card)
      if (!listed.more) break
      before = listed.before
    }
    for (const { title, number } of shown) {
      const card = found.get(title)
      if (card?.number !== number) {
        failures.push(
          `the owner-wide issue.list shows "${title}" as #${card?.number}, the window #${number}`,
        )
        continue
      }
      const read = await issueCall(run, "issue.read", { issue: String(number) })
      if (read.issue.issueId !== card.issueId)
        failures.push(
          `#${number} reads back as ${read.issue.issueId}, not ${card.issueId}`,
        )
    }
  } catch (error) {
    failures.push(`the gateway did not answer for the new tasks: ${explain(error)}`)
  }
}
