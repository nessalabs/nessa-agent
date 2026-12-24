import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { waitForSettledTurn } from "../turns.ts"
import { LEAD_AGENT, agentWorld } from "../world.ts"
import { createLedIssueWithAsk } from "../window/decisions.ts"
import { WITH_WINDOW, openTasks, ownerWindow, row } from "../window/issues-view.ts"

export default story(
  {
    rule: "IDEC-004",
    scenario: "racing-sends-answer-once",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people, agents, abort }) => {
    const agent = agents[LEAD_AGENT]
    const title = "Racing sends answer once"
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

    const ownerWin = await ownerWindow(people)
    const page = ownerWin.page
    await openTasks(page)
    await row(page, title).waitFor({ timeout: 15_000 })
    await row(page, title).click()
    const detail = page.locator(`.issue-detail[aria-label^="#${asked.number} "]`)
    const entry = detail.locator('[data-question-state="open"]')
    await entry.waitFor({ timeout: 15_000 })
    await entry.locator('[data-question-choice="Safari first"] input').click()

    await page.evaluate(
      ({ askId }) => {
        const send = document.querySelector<HTMLButtonElement>("[data-question-send]")
        send?.click()
        window.dispatchEvent(
          new CustomEvent("nessa:open-decisions", { detail: { askId } }),
        )
      },
      { askId: asked.askId },
    )
    await page.keyboard.press("ControlOrMeta+Enter")

    await asApp(people, (client) =>
      waitForSettledTurn(
        client,
        asked.leadId,
        asked.seen,
        (each) => each.userText === "Safari first",
        abort,
        "lead turn answering Safari first",
      ),
    )
    const view = page.locator("[data-decisions-view]")
    if ((await view.count()) > 0) await page.keyboard.press("Escape")
    const decided = detail.locator('[data-question-state="decided"]')
    await decided.waitFor({ timeout: 15_000 })
    assert.ok((await decided.textContent())?.includes("Safari first"))
    await page.waitForTimeout(1_000)
    const answers = await asApp(people, async (client) => {
      const read = await client.calls.sessions.get({ conversationId: asked.leadId })
      return read.messages.filter((each) => each.userText === "Safari first").length
    })
    assert.equal(answers, 1, `lead got the answer ${answers} times, not once`)
    assert.deepEqual(ownerWin.errors(), [])
  },
)
