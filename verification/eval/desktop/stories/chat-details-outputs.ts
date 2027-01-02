import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"
const DETAILS_CARD = '[data-chat-details-card][data-state="open"]'
const OUTPUTS_VIEW = "[data-outputs-view]"
const MD_FILE = "outputs/plan.md"
const MD_NAME = "plan.md"
const HTML_FILE = "outputs/benchmarks.html"
const HTML_NAME = "benchmarks.html"

type Box = {
  readonly left: number
  readonly top: number
  readonly right: number
  readonly bottom: number
}

const within = (inner: Box, outer: Box, slack = 0.5) =>
  inner.left >= outer.left - slack &&
  inner.top >= outer.top - slack &&
  inner.right <= outer.right + slack &&
  inner.bottom <= outer.bottom + slack

export default story(
  {
    rule: "CHATDET-001",
    scenario: "chat-details-outputs-focus-view-and-menu",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const opened = await people.owner.window("chromium", { host: "desktop" })
    const { page } = opened

    await page.setViewportSize({ width: 1280, height: 860 })
    const chatId = await createChatInWindow(
      page,
      client,
      agent,
      "prepare chat for outputs view",
      "outputs view chat ready",
      abort,
    )

    const beforeView = await client.sessions.get({ sessionId: chatId })
    const seen = new Set(beforeView.messages.map((message) => message.turnId))
    await agent.queueTurn({
      steps: [
        {
          do: "write",
          path: MD_FILE,
          text: "# Pane layout plan\n\nSummary of the layout.\n",
        },
        {
          do: "tool",
          title: "publish_file",
          call: {
            server: "nessa-agents",
            tool: "publish_file",
            arguments: { path: MD_FILE },
          },
        },
        {
          do: "write",
          path: HTML_FILE,
          text: "<!doctype html><html><body><h1>Benchmarks</h1></body></html>\n",
        },
        {
          do: "tool",
          title: "publish_file",
          call: {
            server: "nessa-agents",
            tool: "publish_file",
            arguments: { path: HTML_FILE },
          },
        },
        { do: "text", chunks: ["Published plan.md and benchmarks.html."] },
        { do: "end" },
      ],
    })
    await page.getByRole("textbox", { name: "Message" }).first().fill("publish outputs")
    await page.getByRole("button", { name: "Send", exact: true }).first().click()
    await waitFor(
      () => client.sessions.get({ sessionId: chatId }),
      (view) =>
        view.messages.some(
          (message) => !seen.has(message.turnId) && message.status === "completed",
        ),
      abort,
      "publish outputs turn to complete",
    )

    const pane = page.locator(FOCUSED_PANE)
    const button = pane.locator("[data-chat-context-button]")
    await waitFor(
      () => button.count(),
      (count) => count === 1,
      abort,
      "chat details button to render",
    )
    await button.click()
    const card = pane.locator(DETAILS_CARD)
    await waitFor(
      () => card.count(),
      (count) => count === 1,
      abort,
      "chat details card to open",
    )
    assert.equal(await button.getAttribute("aria-expanded"), "true")

    const boxes = await page.evaluate(() => {
      const p = document.querySelector("[data-pane-key][data-pane-focused]")
      const c = p?.querySelector('[data-chat-details-card][data-state="open"]')
      const h = p?.querySelector(".workspace-pane-header")
      const d = p?.querySelector(".workspace-dock")
      if (!p || !c || !h || !d) return null
      return {
        pane: p.getBoundingClientRect().toJSON() as Box,
        card: c.getBoundingClientRect().toJSON() as Box,
        header: h.getBoundingClientRect().toJSON() as Box,
        composer: d.getBoundingClientRect().toJSON() as Box,
      }
    })
    assert.ok(boxes, "measured card, header, composer, and pane")
    assert.ok(boxes.card.top >= boxes.header.bottom - 0.5, "card opens below pane header")
    assert.ok(
      boxes.card.bottom <= boxes.composer.top - 12 + 0.5,
      "card ends at least 12px above composer",
    )
    assert.ok(within(boxes.card, boxes.pane), "card stays within its pane")

    await page.keyboard.press("Escape")
    await waitFor(
      () => page.locator("[data-chat-details-card]").count(),
      (count) => count === 0,
      abort,
      "Escape to close chat details card",
    )
    assert.equal(
      await button.evaluate((element) => element === document.activeElement),
      true,
      "Escape returns focus to chat details button",
    )

    await button.click()
    const outputOpen = page.locator(".chat-context-output-open")
    await waitFor(
      () => outputOpen.count(),
      (count) => count >= 1,
      abort,
      "published output row to appear in chat details card",
    )
    await outputOpen.first().click()
    const view = page.locator(OUTPUTS_VIEW)
    await waitFor(
      () => view.count(),
      (count) => count === 1,
      abort,
      "Outputs focus view to open",
    )
    await waitFor(
      () => page.locator("[data-chat-details-card]").count(),
      (count) => count === 0,
      abort,
      "chat details card to leave the page when Outputs opens",
    )

    const htmlRow = view.locator(`[data-output-row="${HTML_NAME}"]`)
    await waitFor(
      () => htmlRow.count(),
      (count) => count >= 1,
      abort,
      "HTML output row to appear in the Outputs list",
    )
    await htmlRow.first().click()
    await waitFor(
      async () => ((await view.count()) > 0 ? view.getAttribute("data-file-kind") : null),
      (kind) => kind === "html",
      abort,
      "HTML output preview to load",
    )
    assert.equal(
      await view.locator('[data-artifact-action="share"], [data-output-save]').count(),
      1,
      "one button copies or saves the open page",
    )

    await page.locator('[data-slot="focus-view-menu-trigger"]').click()
    await waitFor(
      () => page.locator("[data-output-action]").count(),
      (count) => count >= 4,
      abort,
      "Outputs overflow menu actions to render",
    )
    const actions = await page
      .locator("[data-output-action]")
      .evaluateAll((items) =>
        items.map((item) => item.getAttribute("data-output-action")),
      )
    assert.deepEqual(actions, ["openWindow", "pin", "installApp", "refresh", "delete"])

    await page.locator('[data-output-action="pin"]').click()
    const pinned = page
      .getByRole("list", { name: "Pinned files", includeHidden: true })
      .getByRole("listitem", { includeHidden: true })
      .filter({ hasText: HTML_NAME })
    await waitFor(
      () => pinned.count(),
      (count) => count === 1,
      abort,
      "pinned output row to appear in sidebar",
    )

    await page.getByRole("button", { name: "Show chat" }).click()
    const side = page.locator("[data-chat-views-side]")
    await waitFor(
      () => side.count(),
      (count) => count === 1,
      abort,
      "side chat to open beside Outputs",
    )
    await view.getByRole("button", { name: "Hide chat" }).first().click()
    await waitFor(
      () => side.count(),
      (count) => count === 0,
      abort,
      "Hide chat to remove side chat",
    )

    await page.locator('[data-slot="focus-view-menu-trigger"]').click()
    await waitFor(
      () => page.locator('[data-output-action="delete"]').count(),
      (count) => count === 1,
      abort,
      "Delete menu item to appear",
    )
    await page.locator('[data-output-action="delete"]').click()
    const confirm = page.locator('[data-delete-output-action="confirm"]')
    await waitFor(
      () => confirm.count(),
      (count) => count === 1,
      abort,
      "Delete output confirmation dialog to open",
    )
    await confirm.click()
    await waitFor(
      () => htmlRow.count(),
      (count) => count === 0,
      abort,
      "deleted output to leave the list",
    )
    await waitFor(
      () => pinned.count(),
      (count) => count === 0,
      abort,
      "deleted output pin to leave the sidebar",
    )

    const mdRow = view.locator(`[data-output-row="${MD_NAME}"]`)
    assert.equal(await mdRow.count(), 1, "remaining Markdown output stays in the list")

    await page.keyboard.press("Escape")
    await waitFor(
      () => view.count(),
      (count) => count === 0,
      abort,
      "Escape to close Outputs view",
    )

    assert.deepEqual(opened.errors(), [])
  },
)
