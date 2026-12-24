import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat } from "../pages/chat.ts"
import { STEP_MS, seedConversation } from "../turns.ts"

const LONG_STYLE = Array.from(
  { length: 40 },
  (_, i) => `Line ${i + 1} of the style.`,
).join("\n")

export default story(
  {
    rule: "AGENTSEL-009",
    scenario: "style-writer-typography-and-scroll",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const { conversationId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "seed style writer typography chat",
      abort,
    )

    const window = await people.owner.window("chromium")
    try {
      await window.page.setViewportSize({ width: 1100, height: 720 })
      await openChat(window.page, conversationId)

      await window.page
        .locator(".workspace-sidebar nav")
        .getByText("Conversations", { exact: true })
        .first()
        .hover({ timeout: STEP_MS })
      await window.page
        .locator('[data-channel-settings-open="gateway-conversations"]')
        .click({ timeout: STEP_MS })

      const dialog = window.page.locator("[data-channel-settings]")
      await waitFor(
        async () =>
          (await dialog.count()) > 0
            ? await dialog.isVisible().catch(() => false)
            : false,
        (visible) => visible,
        abort,
        "Channel Settings dialog to open",
      )
      await dialog
        .locator('[data-channel-settings-tab="talk"]')
        .click({ timeout: STEP_MS })

      const control = dialog.locator('[data-reply-style="nessa"]')
      const threads = control.locator('[data-reply-style-role="session"]')
      const trigger = threads.locator("[data-choice-trigger]:enabled")
      await waitFor(
        async () =>
          (await trigger.count()) > 0
            ? await trigger.isVisible().catch(() => false)
            : false,
        (visible) => visible,
        abort,
        "Threads reply-style trigger to become visible",
      )
      await trigger.click({ timeout: STEP_MS })
      await window.page
        .locator('[role="menuitemradio"][data-value="custom"]')
        .first()
        .click({ timeout: STEP_MS })

      const writer = window.page.locator('[data-reply-style-writer="session"]')
      const field = writer.locator('[data-reply-style-text="session"]')
      await waitFor(
        async () =>
          (await field.count()) > 0 ? await field.isVisible().catch(() => false) : false,
        (visible) => visible,
        abort,
        "style writer textarea to become visible",
      )

      const typography = await field.evaluate((el) => {
        const s = getComputedStyle(el)
        const read = s.getPropertyValue("--desktop-text-read").trim()
        const description = el
          .closest("[data-reply-style-writer]")
          ?.querySelector('[data-slot="dialog-description"], p')
        return {
          fontSize: parseFloat(s.fontSize),
          read: parseFloat(read),
          lineHeight: parseFloat(s.lineHeight),
          padding: [s.paddingTop, s.paddingRight, s.paddingBottom, s.paddingLeft].map(
            parseFloat,
          ),
          description: description
            ? parseFloat(getComputedStyle(description).fontSize)
            : 0,
        }
      })
      assert.equal(typography.fontSize, typography.read)
      assert.ok(Math.abs(typography.lineHeight / typography.fontSize - 1.55) <= 0.01)
      assert.equal(typography.padding.join(","), "12,14,12,14")
      assert.ok(typography.description <= typography.fontSize)

      await field.fill(LONG_STYLE)
      const sizes = await field.evaluate(async (el) => {
        const frame = () =>
          new Promise<void>((resolve) => requestAnimationFrame(() => resolve()))
        await frame()
        await frame()
        return {
          height: el.getBoundingClientRect().height,
          scroll: el.scrollHeight,
          client: el.clientHeight,
          limit: (el.ownerDocument.defaultView?.innerHeight ?? 720) * 0.4,
        }
      })
      assert.ok(sizes.height <= sizes.limit + 0.5)
      assert.ok(sizes.scroll > sizes.client)

      const saveBottom = await writer
        .locator('[data-reply-style-save="session"]')
        .evaluate((el) => el.getBoundingClientRect().bottom)
      assert.ok(saveBottom <= 720)
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
