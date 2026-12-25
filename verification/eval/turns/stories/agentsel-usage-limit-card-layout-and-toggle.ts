import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chat, openChat } from "../pages/chat.ts"
import { STEP_MS, seedConversation, sendFromDock, waitForTurn } from "../turns.ts"

const TOGGLE_LABEL = "Auto-continue this project's threads when limits reset"

export default story(
  {
    rule: "AGENTSEL-007",
    scenario: "usage-limit-card-layout-and-toggle",
    needs: ["world.local", "agent.mock", "agent.mock.claude", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const claude = world.agent("claude")
    const { conversationId } = await seedConversation(
      client,
      (turn) => claude.queueTurn(turn),
      "claude",
      "seed usage-limit layout chat",
      abort,
    )

    const window = await people.owner.window("chromium")
    try {
      const dock = await openChat(window.page, conversationId)

      await claude.queueTurn({ steps: [{ do: "usage-limit" }] })
      const limitPrompt = "trigger claude usage limit card"
      const seen = await sendFromDock(client, conversationId, dock, limitPrompt)
      const { turn } = await waitForTurn(
        client,
        conversationId,
        seen,
        limitPrompt,
        abort,
        "claude usage-limit turn to settle as failed",
      )
      assert.equal(turn.status, "failed")
      assert.equal(turn.usageLimit?.provider, "claude")

      const pane = window.page.locator(chat.focusedPane)
      const card = pane.locator("[data-usage-limit]").first()
      await waitFor(
        async () =>
          (await card.count()) > 0 ? await card.isVisible().catch(() => false) : false,
        (visible) => visible,
        abort,
        "usage-limit card to become visible",
      )

      for (const width of [360, 1000]) {
        await window.page.setViewportSize({ width, height: 800 })
        await waitFor(
          () =>
            window.page.evaluate(
              () =>
                document
                  .getAnimations()
                  .filter(
                    (animation) =>
                      animation.playState === "running" &&
                      Number.isFinite(
                        Number(animation.effect?.getComputedTiming().endTime),
                      ),
                  ).length,
            ),
          (running) => running === 0,
          abort,
          `layout animations to settle at width ${width}`,
        )
        await card.evaluate(async () => {
          const frame = () =>
            new Promise<void>((resolve) => requestAnimationFrame(() => resolve()))
          await frame()
          await frame()
        })
        const heading = (
          (await card
            .locator("h3")
            .textContent({ timeout: 1_000 })
            .catch(() => "")) ?? ""
        )
          .replace(/\s+/g, " ")
          .trim()
        assert.ok(heading.endsWith("Usage limit reached"), `heading was ${heading}`)

        const detail = (
          (await card
            .locator("[data-usage-limit-detail]")
            .textContent({ timeout: 1_000 })
            .catch(() => "")) ?? ""
        ).trim()
        assert.equal(detail, "Reset time unknown")

        const cardBox = await card.boundingBox()
        const paneBox = await pane.boundingBox()
        assert.ok(cardBox && paneBox, "card and pane must have bounding boxes")
        assert.ok(
          cardBox.x >= paneBox.x - 1 &&
            cardBox.x + cardBox.width <= paneBox.x + paneBox.width + 1,
          `usage-limit card overflows pane at ${width}px`,
        )
      }

      const bodyText = (await pane.textContent()) ?? ""
      assert.equal(bodyText.includes("Your last turn on this request ended early"), false)
      assert.equal(
        bodyText.includes("The turn could not complete all required work."),
        false,
      )

      const toggle = pane.getByRole("checkbox", { name: TOGGLE_LABEL })
      await waitFor(
        async () =>
          (await toggle.count()) > 0
            ? await toggle.isEnabled().catch(() => false)
            : false,
        (enabled) => enabled,
        abort,
        "usage-limit continuation checkbox to be enabled",
      )
      await toggle.check({ timeout: STEP_MS })
      await waitFor(
        async () =>
          (await client.sessions.get({ sessionId: conversationId }))
            .usageLimitAutoContinue,
        (enabled) => enabled === true,
        abort,
        "gateway usageLimitAutoContinue to become true",
      )
      await toggle.uncheck({ timeout: STEP_MS })
      await waitFor(
        async () =>
          (await client.sessions.get({ sessionId: conversationId }))
            .usageLimitAutoContinue,
        (enabled) => enabled === false,
        abort,
        "gateway usageLimitAutoContinue to become false",
      )
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
