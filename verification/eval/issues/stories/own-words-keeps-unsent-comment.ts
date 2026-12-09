import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { LEAD_AGENT, agentWorld } from "../world.ts"
import { createLedIssueWithAsk } from "../window/decisions.ts"
import { WITH_WINDOW, openTasks, ownerWindow, row } from "../window/issues-view.ts"

export default story(
  {
    rule: "IDEC-003",
    scenario: "own-words-answer-keeps-the-unsent-comment",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people, agents, abort }) => {
    const agent = agents[LEAD_AGENT]
    const title = "Own words answer keeps unsent comment"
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

    const comment = detail.getByLabel("Leave a comment")
    await comment.fill("A comment not sent yet")
    await entry.locator("[data-question-own]").click()
    const box = detail.locator(".issue-comment-box[data-answering]")
    await box.waitFor({ timeout: 5_000 })
    const focused = await page.evaluate(
      () => document.activeElement?.closest("[data-answering]") !== null,
    )
    assert.equal(focused, true, "bound comment box did not take focus")

    const answer = box.getByRole("textbox")
    for (const draft of ["", "   "]) {
      await answer.fill(draft)
      await box.locator("[data-question-own-send]").click()
      await page.waitForTimeout(200)
      const back = await page.evaluate(
        () =>
          document.activeElement?.closest("[data-answering]") !== null &&
          document.activeElement?.tagName === "TEXTAREA",
      )
      assert.equal(back, true, `Send with ${JSON.stringify(draft)} did not keep focus`)
      assert.equal(await detail.locator('[data-question-state="open"]').count(), 1)
    }

    await box.getByRole("button", { name: "Cancel" }).click()
    await box.waitFor({ state: "detached", timeout: 5_000 })
    assert.equal(await comment.inputValue(), "A comment not sent yet")
    assert.deepEqual(window.errors(), [])
  },
)
