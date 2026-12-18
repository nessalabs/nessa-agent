import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { LEAD_AGENT, agentWorld } from "../world.ts"
import { createLedIssueWithAsk, openDecisionsOn } from "../window/decisions.ts"
import { WITH_WINDOW, openTasks, ownerWindow, row } from "../window/issues-view.ts"

export default story(
  {
    rule: "IDEC-004",
    scenario: "pick-shows-in-both-places",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people, agents, abort }) => {
    const agent = agents[LEAD_AGENT]
    const title = "Pick shows on issue and Needs you"
    const asked = await asApp(people, (client) =>
      createLedIssueWithAsk(
        client,
        agent,
        {
          title,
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
    await row(page, title).waitFor({ timeout: 15_000 })
    await row(page, title).click()
    const detail = page.locator(`.issue-detail[aria-label^="#${asked.number} "]`)
    const entry = detail.locator('[data-question-state="open"]')
    await entry.waitFor({ timeout: 15_000 })
    await entry.locator('[data-question-choice="Firefox first"] input').click()

    await openDecisionsOn(page, asked.askId, abort)
    const onAsk = page.locator(`[data-decisions-decide="${asked.askId}"]`)
    assert.equal(
      await onAsk
        .locator('[data-decisions-choice="Firefox first"]')
        .getAttribute("aria-checked"),
      "true",
      "pick on the issue page did not show checked in Needs you",
    )
    await page.keyboard.press("Escape")
    await page
      .locator("[data-decisions-view]")
      .waitFor({ state: "detached", timeout: 10_000 })
    assert.deepEqual(window.errors(), [])
  },
)
