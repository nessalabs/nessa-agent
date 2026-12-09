import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { waitForSettledTurn } from "../turns.ts"
import { LEAD_AGENT, agentWorld } from "../world.ts"
import { createLedIssueWithAsk } from "../window/decisions.ts"
import { WITH_WINDOW, openTasks, ownerWindow, row } from "../window/issues-view.ts"

export default story(
  {
    rule: "IDEC-002",
    scenario: "decided-question-reads-decided-with-its-label",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people, agents, abort }) => {
    const agent = agents[LEAD_AGENT]
    const title = "Decided question reads Decided"
    const asked = await asApp(people, (client) =>
      createLedIssueWithAsk(
        client,
        agent,
        {
          title,
          question: "Play the intro sound?",
          choices: [
            { label: "Play it", consequence: "Plays once on first launch." },
            { label: "Leave it off", consequence: "Quiet, once, and never again." },
          ],
          recommended: 0,
          reason: "Gives feedback on launch.",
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
    await entry.locator('[data-question-choice="Leave it off"] input').click()
    await entry.locator("[data-question-send]").click()

    await asApp(people, (client) =>
      waitForSettledTurn(
        client,
        asked.leadId,
        asked.seen,
        (each) => each.userText === "Leave it off",
        abort,
        "lead turn answering Leave it off to settle",
      ),
    )

    const decided = detail.locator('[data-question-state="decided"]')
    await decided.waitFor({ timeout: 15_000 })
    const text = await decided.innerText()
    assert.ok(text.includes("Decided"), `entry reads ${JSON.stringify(text)}`)
    assert.ok(text.includes("Leave it off"), `entry reads ${JSON.stringify(text)}`)

    await detail.getByRole("button", { name: "Activity", exact: true }).click()
    const activityRow = detail.locator('.issue-event[data-change="decided"]')
    await activityRow.waitFor({ timeout: 10_000 })
    const activityText = await activityRow.innerText()
    assert.ok(
      activityText.includes("You decided") && activityText.includes("Leave it off"),
      `Activity row reads ${JSON.stringify(activityText)}`,
    )
    assert.deepEqual(window.errors(), [])
  },
)
