import {
  ISSUE_BRIEF,
  SAYS,
  issueSaid,
} from "../../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { join } from "node:path"
import { css, keys, names } from "../selectors.mjs"
import { waitFor } from "../gateway-stack.mjs"
import { readWithReviews } from "../../../../../scripts/conversation-smoke/reviews.mjs"
import { closeSettings, ended, turnText } from "../stress-shared.mjs"

export async function briefed(run, conversationId, issue, failures) {
  const head = `${ISSUE_BRIEF}${issue.number} (${issue.issueId}).`
  let view
  const turn = await waitFor(async () => {
    view = await readWithReviews(run.client, conversationId).catch(() => undefined)
    const found = view?.messages.find((each) => each.userText.includes(head))
    return found && ended(found) ? found : undefined
  }, 60_000)
  if (!turn) {
    failures.push(
      `the lead thread was never sent its brief: ${JSON.stringify(view?.messages.map((each) => [each.status, each.userText.slice(0, 60)]))}`,
    )
    return null
  }
  const copies = view.messages.filter((each) => each.userText.includes(ISSUE_BRIEF))
  if (copies.length !== 1)
    failures.push(`the lead thread was sent ${copies.length} briefs, not one`)
  if (turn.status !== "completed")
    failures.push(`the brief's turn ended ${turn.status}, so the lead never ran`)
  if (!turn.userText.includes(issue.title))
    failures.push("the brief does not carry the issue's title")
  const mine = issueSaid(turnText(turn), SAYS.issueBriefed)?.mine
  if (
    !mine?.issues?.some?.(
      (each) => each.issueId === issue.issueId && each.yourRole === "lead",
    )
  )
    failures.push(
      `the briefed lead's my_issues does not list the issue as led: ${JSON.stringify(mine)}`,
    )
  return new Set(view.messages.map((each) => each.executionId))
}

export async function projectShot(run, name) {
  if (!run.evidence) return
  await run.page.waitForTimeout(300)
  await run.page.screenshot({ path: join(run.evidence, `project-tabs-${name}.png`) })
}

export async function openProjectTab(page, item) {
  await page.getByRole("button", { name: "New tab", exact: true }).click()
  await page
    .locator(".project-new-tab-tile", {
      has: page.locator(".project-new-tab-tile-label", {
        hasText: new RegExp(`^${item}$`),
      }),
    })
    .click()
}

export async function openProjectTasksList(page) {
  await openProjectTab(page, "Tasks")
  const back = page.locator(".project-page [aria-label='Back to the tasks']")
  if (await back.isVisible()) await back.click()
}

export async function chooseLayout(page, label) {
  if (!(await page.$(css.settings))) await page.keyboard.press(keys.settings)
  await page.locator(css.settingsCategory, { hasText: names.workspaceSettings }).click()
  await page.locator(css.settingsTab, { hasText: "Layout" }).click()
  await page.getByRole("radiogroup").getByText(label, { exact: true }).click()
  await closeSettings(page)
}
