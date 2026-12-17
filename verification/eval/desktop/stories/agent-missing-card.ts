import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { STEP_MS, closeTakesItAway, refusedClaudeSetup } from "../pages/agent-setup.ts"

export default story(
  {
    rule: "AGENTMISS-001",
    scenario: "short-card-in-chat",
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
    const { abort } = context
    const setup = await refusedClaudeSetup(
      context,
      "not-installed",
      "Claude isn’t installed",
    )
    const { card, pane, title, reads } = setup
    try {
      assert.equal(await card.locator(".agent-mark-card-text p").count(), 0)
      assert.deepEqual(
        await card
          .locator("button")
          .evaluateAll((buttons) =>
            buttons.map(
              (button) => button.textContent?.trim() || button.getAttribute("aria-label"),
            ),
          ),
        ["Retry", "Close"],
      )
      const box = await card.boundingBox()
      const paneBox = await pane.boundingBox()
      assert.ok(box && paneBox, "the card and its pane have boxes")
      assert.ok(box.height <= 90, `card height ${box.height} is one short row`)
      assert.ok(
        box.x >= paneBox.x - 1 && box.x + box.width <= paneBox.x + paneBox.width + 1,
        "the card stays inside its pane",
      )

      const before = reads()
      await card.getByRole("button", { name: "Retry" }).click({ timeout: STEP_MS })
      await waitFor(
        async () => ({
          reads: reads(),
          title: (await title.textContent({ timeout: 1_000 }).catch(() => "")) ?? "",
          held: await card
            .getByRole("button", { name: "Retry" })
            .isDisabled()
            .catch(() => true),
        }),
        (seen) =>
          seen.reads > before && seen.title === "Claude isn’t installed" && !seen.held,
        abort,
        "Retry to read readiness again and keep the short card",
      )
      await closeTakesItAway(setup, abort)
    } finally {
      await setup.window.close()
    }
  },
)
