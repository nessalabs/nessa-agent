import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { artifactsNamed } from "../artifacts.ts"
import { INVESTIGATION, claim, openInvestigation } from "../investigation.ts"
import { showInvestigation } from "../steps/artifacts.ts"

const WRONG = "“The list stays empty.” is not right: it has one project"
const NOTE = "with the field it shows."
const RIGHT = "The list has one project of two."

export default story(
  {
    rule: "INVESTIGATE-011",
    scenario: "a-person-says-a-step-is-not-right",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async (parts) => {
    const { abort } = parts
    const { client, window, page, chat, shown, asks } = await openInvestigation(parts)
    const artifactId = (await artifactsNamed(client, chat, INVESTIGATION))[0]?.artifactId
    assert.ok(artifactId)
    await asks(
      "what causes it?",
      [
        showInvestigation({
          artifactId,
          claims: [
            { id: "empty", becauseOf: ["cause"], tie: "tested", tieNote: NOTE },
            claim("cause", "A field is missing.", "missing field ownBranches"),
          ],
        }),
      ],
      "looked",
    )
    const step = page.locator('[data-claim="empty"]')
    await step.getByText(`Tested: ${NOTE}`).click()
    const hit = await step.locator("[data-hit]").textContent()
    const sent = (await client.sessions.get({ sessionId: chat })).messages.length
    await step.getByRole("button", { name: "Not right? Tell the agent" }).click()
    const composer = page.locator("[data-chat-views-side]").getByRole("textbox", {
      name: "Message",
    })
    const written = (words: string) =>
      waitFor(
        async () => (await composer.innerText()).replace(/\s+/g, " ").trim(),
        (text) => text === words,
        abort,
        `the composer to say ${words}`,
      )
    await written("“The list stays empty.” is not right:")
    await page.keyboard.type("it has one project")
    await written(WRONG)
    assert.equal(
      (await client.sessions.get({ sessionId: chat })).messages.length,
      sent,
      "nothing is sent",
    )

    await asks(
      WRONG,
      [
        showInvestigation({
          artifactId,
          claims: [{ id: "empty", say: RIGHT, tie: "guess" }],
        }),
      ],
      "corrected",
    )
    await waitFor(
      () => step.locator(".investigation-line-say").innerText(),
      (say) => say.split(/\n+/).join("|") === `${RIGHT}|A guess`,
      abort,
      "the open page to show the correction",
    )
    assert.equal(
      await step.locator("[data-hit]").textContent(),
      hit,
      "its evidence stays",
    )
    assert.equal(await shown.locator("[data-claim]").count(), 2)
    assert.deepEqual(window.errors(), [])
  },
)
