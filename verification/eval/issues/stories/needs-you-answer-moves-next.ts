import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { waitForSettledTurn } from "../turns.ts"
import { LEAD_AGENT, agentWorld } from "../world.ts"
import { createLedIssueWithAsk, openDecisionsOn } from "../window/decisions.ts"
import { WITH_WINDOW, openTasks, ownerWindow } from "../window/issues-view.ts"

export default story(
  {
    rule: "IDEC-005",
    scenario: "answer-moves-to-the-next-waiting-ask",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people, agents, abort }) => {
    const agent = agents[LEAD_AGENT]
    const first = await asApp(people, (client) =>
      createLedIssueWithAsk(
        client,
        agent,
        {
          title: "First ask answered",
          question: "Ship Safari first?",
          choices: [
            { label: "Safari first", consequence: "Ships Safari." },
            { label: "Later", consequence: "Waits." },
          ],
          recommended: 0,
          reason: "Ready.",
        },
        abort,
      ),
    )
    const second = await asApp(people, (client) =>
      createLedIssueWithAsk(
        client,
        agent,
        {
          title: "Second ask waiting",
          question: "Ship Firefox next?",
          choices: [
            { label: "Firefox next", consequence: "Ships Firefox." },
            { label: "Later", consequence: "Waits." },
          ],
          recommended: 0,
          reason: "Ready.",
        },
        abort,
      ),
    )

    const window = await ownerWindow(people)
    const page = window.page
    await openTasks(page)
    await openDecisionsOn(page, first.askId, abort)
    const view = page.locator("[data-decisions-view]")
    await page.keyboard.press("1")
    await page.keyboard.press("ControlOrMeta+Enter")
    await asApp(people, (client) =>
      waitForSettledTurn(
        client,
        first.leadId,
        first.seen,
        (each) => each.userText === "Safari first",
        abort,
        "first ask answer to settle",
      ),
    )
    await view
      .locator(`[data-decisions-decide="${second.askId}"]`)
      .waitFor({ timeout: 15_000 })
    await page.keyboard.press("Escape")
    await view.waitFor({ state: "detached", timeout: 10_000 })
    assert.deepEqual(window.errors(), [])
  },
)
