import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { LEAD_AGENT, agentWorld } from "../world.ts"
import { createLedIssueWithAsk, openDecisionsOn } from "../window/decisions.ts"
import { WITH_WINDOW, openTasks, ownerWindow } from "../window/issues-view.ts"

export default story(
  {
    rule: "IDEC-005",
    scenario: "opens-on-the-ask-with-its-place",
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
          title: "First waiting ask",
          question: "Ship Safari first?",
          choices: [
            { label: "Yes", consequence: "Ships Safari." },
            { label: "No", consequence: "Waits." },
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
          title: "Second waiting ask",
          question: "Ship Firefox next?",
          choices: [
            { label: "Yes", consequence: "Ships Firefox." },
            { label: "No", consequence: "Waits." },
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
    await openDecisionsOn(page, second.askId, abort)
    const view = page.locator("[data-decisions-view]")
    const onSecond = view.locator(`[data-decisions-decide="${second.askId}"]`)
    const counterText = ((await view.locator("[data-decisions-of]").textContent()) ?? "")
      .replace(/\s+/g, " ")
      .trim()
    const match = /^(\d+) \/ (\d+)$/.exec(counterText)
    assert.ok(match, `Needs you counter reads ${JSON.stringify(counterText)}`)
    const at = Number(match[1])
    const total = Number(match[2])
    assert.ok(at >= 1 && at <= total && total >= 2, `unexpected place ${counterText}`)

    const stepForward = at < total ? "j" : "k"
    const stepBack = at < total ? "k" : "j"
    await page.keyboard.press(stepForward)
    await onSecond.waitFor({ state: "detached", timeout: 5_000 })
    await view
      .locator(`[data-decisions-decide="${first.askId}"]`)
      .waitFor({ timeout: 5_000 })
    await page.keyboard.press(stepBack)
    await onSecond.waitFor({ timeout: 5_000 })
    await page.keyboard.press("Escape")
    await view.waitFor({ state: "detached", timeout: 10_000 })
    assert.deepEqual(window.errors(), [])
  },
)
