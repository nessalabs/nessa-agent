import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { LEAD_AGENT, agentWorld } from "../world.ts"
import { createLedIssueWithAsk } from "../window/decisions.ts"
import { WITH_WINDOW, openTasks, ownerWindow, row } from "../window/issues-view.ts"

export default story(
  {
    rule: "IDEC-003",
    scenario: "large-question-opens-needs-you",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people, agents, abort }) => {
    const agent = agents[LEAD_AGENT]
    const title = "Large question opens Needs you"
    const asked = await asApp(people, (client) =>
      createLedIssueWithAsk(
        client,
        agent,
        {
          title,
          question: "Where should RateLimit headers be set?",
          choices: [
            {
              label: "In the gateway",
              consequence:
                "Every client gets the same rate-limit headers from the gateway response layer without changing upstream handlers or adapters.",
            },
            {
              label: "In the edge proxy",
              consequence: "Only external requests see rate-limit headers.",
            },
            {
              label: "Per route handler",
              consequence: "Each endpoint sets its own headers independently.",
            },
          ],
          recommended: 0,
          reason: "One owner in the gateway.",
        },
        abort,
      ),
    )

    const window = await ownerWindow(people)
    const page = window.page
    await openTasks(page)
    await row(page, title).waitFor({ timeout: 15_000 })
    await row(page, title).click()
    const detail = page.locator(`.issue-detail[aria-label^="#${asked.number} "]`)
    const entry = detail.locator(
      '[data-question-state="open"][data-question-size="full"]',
    )
    await entry.waitFor({ timeout: 15_000 })
    const text = await entry.innerText()
    assert.ok(text.includes("3 choices"), `summary reads ${JSON.stringify(text)}`)
    assert.ok(
      text.includes("suggests In the gateway"),
      `summary reads ${JSON.stringify(text)}`,
    )
    await entry.locator("[data-question-open]").click()
    await page
      .locator(`[data-decisions-decide="${asked.askId}"]`)
      .waitFor({ timeout: 10_000 })
    await page.keyboard.press("Escape")
    await page
      .locator("[data-decisions-view]")
      .waitFor({ state: "detached", timeout: 10_000 })
    assert.deepEqual(window.errors(), [])
  },
)
