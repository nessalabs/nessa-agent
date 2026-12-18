import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { waitForSettledTurn } from "../turns.ts"
import { LEAD_AGENT, agentWorld } from "../world.ts"
import { createLedIssueWithAsk, openDecisionsOn } from "../window/decisions.ts"
import { WITH_WINDOW, openTasks, ownerWindow } from "../window/issues-view.ts"

export default story(
  {
    rule: "IDEC-004",
    scenario: "answered-ask-is-offered-nowhere",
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
          title: "Answered ask is offered nowhere",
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
    const onAsk = page.locator(`[data-decisions-decide="${asked.askId}"]`)
    const first = await onAsk
      .locator("[data-decisions-choice]")
      .first()
      .getAttribute("data-decisions-choice")
    assert.ok(first, "first choice has no label")
    await page.keyboard.press("1")
    await page.waitForFunction(
      ({ askId, label }) => {
        const letter = document.querySelector<HTMLElement>(
          `[data-decisions-decide="${askId}"] [data-decisions-choice="${label}"]`,
        )
        return letter?.getAttribute("aria-checked") === "true"
      },
      { askId: asked.askId, label: first },
      { timeout: 5_000 },
    )
    await page.keyboard.press("ControlOrMeta+Enter")
    await asApp(people, (client) =>
      waitForSettledTurn(
        client,
        asked.leadId,
        asked.seen,
        (each) => each.userText === first,
        abort,
        `lead turn answering ${first}`,
      ),
    )
    await onAsk.waitFor({ state: "detached", timeout: 15_000 })
    await page.waitForTimeout(1_000)
    const answers = await asApp(people, async (client) => {
      const read = await client.conversation.read(asked.leadId)
      return read.messages.filter((each) => each.userText === first).length
    })
    assert.equal(answers, 1, `lead got the answer ${answers} times, not once`)
    assert.deepEqual(window.errors(), [])
  },
)
