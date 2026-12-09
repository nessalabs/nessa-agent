import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chat, openChat } from "../pages/chat.ts"
import {
  STEP_MS,
  replyText,
  seedConversation,
  sendFromDock,
  waitForTurn,
} from "../turns.ts"

export default story(
  {
    rule: "AGENTSEL-006",
    scenario: "provider-sign-in-card-layout-and-retry",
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
      "seed provider sign-in layout chat",
      abort,
    )

    const window = await people.owner.window("chromium")
    try {
      const dock = await openChat(window.page, conversationId)
      const pane = window.page.locator(chat.focusedPane)

      await claude.queueTurn({ steps: [{ do: "sign-in-expired" }] })
      const expiredPrompt = "trigger claude sign-in-expired card"
      const seen = await sendFromDock(client, conversationId, dock, expiredPrompt)
      const { view: afterExpired, turn } = await waitForTurn(
        client,
        conversationId,
        seen,
        expiredPrompt,
        abort,
        "sign-in-expired turn to settle as failed",
      )
      assert.equal(turn.status, "failed")

      const card = pane.locator(".provider-sign-in").first()
      const signInButton = card.locator('[data-action="sign-in"]')
      const retryButton = card.locator("button.is-quiet")
      await waitFor(
        async () =>
          (await card.count()) > 0 ? await card.isVisible().catch(() => false) : false,
        (visible) => visible,
        abort,
        "provider sign-in recovery card to become visible",
      )

      for (const width of [360, 1000]) {
        await window.page.setViewportSize({ width, height: 700 })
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
        const cardBox = await card.boundingBox()
        const paneBox = await pane.boundingBox()
        const buttonBox = await signInButton.boundingBox()
        assert.ok(
          cardBox && paneBox && buttonBox,
          "card, pane, and sign-in button must have boxes",
        )
        assert.ok(cardBox.height <= 130, `card height ${cardBox.height} exceeds 130px`)
        assert.ok(
          cardBox.x >= paneBox.x - 1 &&
            cardBox.x + cardBox.width <= paneBox.x + paneBox.width + 1,
          `card overflows pane at viewport width ${width}`,
        )
        assert.ok(
          buttonBox.x + buttonBox.width <= cardBox.x + cardBox.width + 1,
          `sign-in button overflows card at width ${width}`,
        )
      }

      const heading = (
        (await card
          .locator("h3")
          .textContent({ timeout: 1_000 })
          .catch(() => "")) ?? ""
      ).trim()
      assert.equal(heading, "Your Claude login expired")
      const retryLabel = (
        (await retryButton.textContent({ timeout: 1_000 }).catch(() => "")) ?? ""
      ).trim()
      assert.equal(retryLabel, "Try again")

      const retryReply = "Recovered after clicking Try again."
      await claude.queueTurn({
        steps: [{ do: "text", chunks: [retryReply] }, { do: "end" }],
      })
      const beforeRetry = new Set(afterExpired.messages.map((each) => each.executionId))
      await retryButton.click({ timeout: STEP_MS })

      await waitFor(
        async () => (await card.count()) === 0,
        (gone) => gone,
        abort,
        "provider sign-in card to detach after Try again",
      )
      const { turn: retryTurn } = await waitForTurn(
        client,
        conversationId,
        beforeRetry,
        expiredPrompt,
        abort,
        "retry turn after Try again to complete",
      )
      assert.equal(retryTurn.status, "completed")
      assert.ok(replyText(retryTurn).includes(retryReply))
      await waitFor(
        async () =>
          (await pane.count()) > 0
            ? ((await pane.textContent({ timeout: 1_000 }).catch(() => "")) ?? "")
            : "",
        (text) => text.includes(retryReply),
        abort,
        "retry reply text to appear in transcript",
      )
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
