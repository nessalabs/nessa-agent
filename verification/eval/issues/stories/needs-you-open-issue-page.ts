import assert from "node:assert/strict"
import { story, waitFor } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { LEAD_AGENT, agentWorld } from "../world.ts"
import { createLedIssueWithAsk, openDecisionsOn } from "../window/decisions.ts"
import { WITH_WINDOW, openTasks, ownerWindow } from "../window/issues-view.ts"

export default story(
  {
    rule: "IDEC-005",
    scenario: "open-issue-shows-the-issue-page",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people, agents, abort }) => {
    const agent = agents[LEAD_AGENT]
    const asked = await asApp(people, (client) =>
      createLedIssueWithAsk(
        client,
        agent,
        {
          title: "Open issue from Needs you",
          question: "Ship the Safari fix first?",
          choices: [
            { label: "Safari first", consequence: "Safari export is fixed first." },
            { label: "Firefox first", consequence: "Firefox upload is fixed first." },
          ],
          recommended: 0,
          reason: "Most reports come from Safari.",
        },
        abort,
      ),
    )

    const window = await ownerWindow(people)
    const page = window.page
    await openTasks(page)
    await openDecisionsOn(page, asked.askId, abort)
    const view = page.locator("[data-decisions-view]")
    const link = view.locator("[data-decisions-issue]")
    await waitFor(
      async () => (await link.textContent().catch(() => null))?.trim() ?? "",
      (text) => text === `Open task #${asked.number}`,
      abort,
      `Needs you issue link to read "Open task #${asked.number}"`,
    )
    await link.click()
    await view.waitFor({ state: "detached", timeout: 10_000 })
    await page
      .locator(`.issue-detail[aria-label^="#${asked.number} "]`)
      .waitFor({ timeout: 10_000 })
    assert.deepEqual(window.errors(), [])
  },
)
