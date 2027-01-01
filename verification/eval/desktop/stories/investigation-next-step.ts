import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openInvestigation } from "../investigation.ts"

const STEP = "Add ownBranches to the made-up projects."
const WRITTEN = "After lunch, please."

export default story(
  {
    rule: "INVESTIGATE-008",
    scenario: "the-next-step-joins-the-words-in-the-composer",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async (parts) => {
    const { abort } = parts
    const { client, window, page, chat, shown } = await openInvestigation(parts, {
      next: { do: STEP, touches: "tests" },
    })
    const composer = page.locator("[data-chat-views-side]").getByRole("textbox", {
      name: "Message",
    })
    await composer.fill(WRITTEN)
    const sent = (await client.sessions.get({ sessionId: chat })).messages.length
    await shown.getByRole("button", { name: "Ask in the chat" }).click()
    await waitFor(
      async () => (await composer.innerText()).replace(/\s+/g, " ").trim(),
      (words) => words === `${WRITTEN} ${STEP}`,
      abort,
      "the next step to join the words in the composer",
    )
    assert.equal(
      (await client.sessions.get({ sessionId: chat })).messages.length,
      sent,
      "nothing is sent",
    )
    assert.deepEqual(window.errors(), [])
  },
)
