import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"
const CONTEXT_BUTTON = "[data-chat-context-button]"
const DETAILS_CARD = '[data-chat-details-card][data-state="open"]'

export default story(
  {
    rule: "LEASEDET-001",
    scenario: "chat-details-card-layout-and-non-overflow-across-widths",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const windowHandle = await people.owner.window("chromium", { host: "desktop" })
    const { page } = windowHandle

    await page.setViewportSize({ width: 1280, height: 800 })
    await createChatInWindow(
      page,
      client,
      agent,
      "lease details inspection prompt",
      "lease details inspection reply",
      abort,
    )

    for (const width of [600, 1280]) {
      await page.setViewportSize({ width, height: 800 })
      const button = page.locator(`${FOCUSED_PANE} ${CONTEXT_BUTTON}`).first()
      await waitFor(
        () => button.isVisible(),
        (visible) => visible,
        abort,
        `width ${width}: chat details button to be visible`,
      )
      await button.click()
      const card = page.locator(`${FOCUSED_PANE} ${DETAILS_CARD}`).first()
      await waitFor(
        () => card.isVisible(),
        (visible) => visible,
        abort,
        `width ${width}: chat details card to open`,
      )
      const measured = await page.evaluate((sel) => {
        const node = document.querySelector(sel)
        if (!node) return null
        const box = node.getBoundingClientRect()
        return {
          width: box.width,
          right: box.right,
          left: box.left,
          viewport: document.documentElement.clientWidth,
          overflow: node.scrollWidth > node.clientWidth + 1,
        }
      }, `${FOCUSED_PANE} ${DETAILS_CARD}`)
      assert.ok(measured && measured.width > 0, `width ${width}: details card measured`)
      assert.equal(measured.overflow, false, `width ${width}: card does not overflow`)
      assert.ok(
        measured.left >= -1 && measured.right <= measured.viewport + 1,
        `width ${width}: card fits within viewport`,
      )
      await page.keyboard.press("Escape")
      await waitFor(
        () => page.locator("[data-chat-details-card]").count(),
        (count) => count === 0,
        abort,
        `width ${width}: Escape to close details card`,
      )
    }

    assert.deepEqual(windowHandle.errors(), [])
  },
)
