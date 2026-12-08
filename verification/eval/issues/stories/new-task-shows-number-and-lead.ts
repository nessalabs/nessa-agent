import assert from "node:assert/strict"
import { story, waitFor } from "../../src/index.ts"
import { madeSince, sessions } from "../agent-sessions.ts"
import { asApp, everyIssue } from "../client.ts"
import { LEAD_AGENT, agentWorld } from "../world.ts"
import { WITH_WINDOW, openProjectTasks, ownerWindow, row } from "../window/issues-view.ts"

function rowAs({ title, status }: { title: string; status: string | null }) {
  const found = Array.from(document.querySelectorAll(".issues-list-row")).find(
    (each) => each.querySelector(".issue-title")?.textContent === title,
  )
  if (found === undefined) return null
  const seen = {
    status: found.querySelector("[data-status]")?.getAttribute("data-status") ?? null,
    number: found.querySelector(".issue-number")?.textContent ?? "",
  }
  if (status === null) return seen
  return seen.status === status && /^\d+$/.test(seen.number) ? seen : null
}

export default story(
  {
    rule: "IBOARD-003",
    scenario: "new-task-shows-its-number-and-lead",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people, agents, abort }) => {
    const agent = agents[LEAD_AGENT]
    const window = await ownerWindow(people)
    const page = window.page
    await openProjectTasks(page)
    const before = await sessions(agent)
    const title = "Write the release notes"
    await page.getByRole("button", { name: "New task", exact: true }).click()
    await page.getByRole("dialog").locator("textarea").fill(title)
    await page.getByRole("dialog").getByLabel("Hand to").selectOption({ label: "Codex" })
    await page
      .getByRole("dialog")
      .getByRole("button", { name: "Create task", exact: true })
      .click()
    await row(page, title).waitFor({ timeout: 15_000 })
    const shown = await page
      .waitForFunction(rowAs, { title, status: "working" }, { timeout: 15_000 })
      .then((handle) => handle.jsonValue())
      .catch(async () => {
        const seen = await page.evaluate(rowAs, { title, status: null })
        throw new Error(
          `"${title}" never showed numbered as Working: ${JSON.stringify(seen)}`,
        )
      })
    const listed = await asApp(people, async (client) =>
      (await everyIssue(client, "default")).find((each) => each.title === title),
    )
    assert.ok(shown, "the window shows no numbered row")
    assert.ok(listed, "the gateway has no task with that title")
    assert.equal(
      Number(shown.number),
      listed.number,
      "the window's number is the gateway's",
    )
    assert.equal(listed.status, "working")
    assert.ok(listed.lead?.threadId, "the task has no lead thread")
    const after = await waitFor(
      () => sessions(agent),
      (now) => madeSince(before, now).length > 0,
      abort,
      "the lead's session in the agent's frames",
    )
    const started = madeSince(before, after)
    assert.equal(started.length, 1, `the default agent started ${started.length} threads`)
    assert.deepEqual(window.errors(), [])
  },
)
