import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { closeTakesItAway, refusedClaudeSetup } from "../pages/agent-setup.ts"

export default story(
  {
    rule: "AGENTMISS-002",
    scenario: "sign-in-card-in-chat",
    needs: [
      "world.local",
      "agent.mock",
      "agent.mock.claude",
      "world.window.chromium",
      "world.window.host",
    ],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async (context) => {
    const setup = await refusedClaudeSetup(
      context,
      "needs-authentication",
      "Claude isn’t signed in",
      false,
    )
    const { card, pane } = setup
    try {
      const form = card.locator(".agent-mark-card-steps form")
      await waitFor(
        () => form.count(),
        (count) => count === 1,
        context.abort,
        "the key form to show inside the card once the host says it cannot open the sign-in",
      )
      const actions = card.locator(".agent-mark-card-actions button")
      assert.deepEqual(
        await actions.evaluateAll((buttons) =>
          buttons.map(
            (button) => button.textContent?.trim() || button.getAttribute("aria-label"),
          ),
        ),
        ["Retry", "Close"],
        "a host that cannot open the sign-in offers no Sign in button",
      )
      assert.equal(await form.locator("input").count(), 1)
      const box = await card.boundingBox()
      const paneBox = await pane.boundingBox()
      assert.ok(box && paneBox, "the card and its pane have boxes")
      assert.ok(
        box.x >= paneBox.x - 1 && box.x + box.width <= paneBox.x + paneBox.width + 1,
        "the card stays inside its pane",
      )
      const formBox = await form.boundingBox()
      assert.ok(
        formBox &&
          formBox.y > box.y &&
          formBox.y + formBox.height <= box.y + box.height + 1,
        "the key form sits under the title, inside the card",
      )
      for (const each of await actions.all()) {
        const button = await each.boundingBox()
        assert.ok(
          button && button.x + button.width <= box.x + box.width + 1,
          "every action stays inside the card",
        )
      }
      await closeTakesItAway(setup, context.abort)
    } finally {
      await setup.window.close()
    }
  },
)
