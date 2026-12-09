import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { waitForSettledTurn } from "../turns.ts"
import { LEAD_AGENT, agentWorld } from "../world.ts"
import { createLedIssueWithAsk } from "../window/decisions.ts"
import { WITH_WINDOW, openTasks, ownerWindow, row } from "../window/issues-view.ts"

export default story(
  {
    rule: "IDEC-003",
    scenario: "small-question-is-answered-in-place",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people, agents, abort }) => {
    const agent = agents[LEAD_AGENT]
    const title = "Small question answered inline"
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
    const entry = detail.locator(
      '[data-question-state="open"][data-question-size="inline"]',
    )
    await entry.waitFor({ timeout: 15_000 })
    const labels = await entry
      .locator("[data-question-choice]")
      .evaluateAll((each) => each.map((one) => one.getAttribute("data-question-choice")))
    assert.deepEqual(labels, ["Safari first", "Firefox first"])
    const text = await entry.innerText()
    assert.ok(text.includes("Suggested"), "inline question has no Suggested mark")
    assert.ok(
      text.includes("Safari export is fixed first."),
      "inline question has no consequence",
    )
    assert.equal(
      await entry.locator("[data-question-send]").isDisabled(),
      true,
      "Send must wait for a pick",
    )
    await entry.locator('[data-question-choice="Safari first"] input').click()
    assert.equal(
      await entry.locator("[data-question-send]").isDisabled(),
      false,
      "Send must enable after a pick",
    )
    await entry.locator("[data-question-send]").click()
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
    await detail.locator('[data-question-state="decided"]').waitFor({ timeout: 15_000 })
    assert.deepEqual(window.errors(), [])
  },
)
