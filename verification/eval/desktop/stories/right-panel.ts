import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"
import { createChatInWindow, sendAndExpectReply } from "../pages/workspace.ts"

const PANE = "[data-pane-key]"
const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"
const PANE_HEADER = ".workspace-pane-header"
const PANEL = "#workspace-panel"

export default story(
  {
    rule: "PANEL-001",
    scenario: "panel-open-expand-new-session-and-close",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const window = await people.owner.window("chromium")
    const page = window.page

    const chatId = await createChatInWindow(
      page,
      client,
      agent,
      "open chat for right panel check",
      "panel check ready",
      abort,
    )

    const panel = page.locator(PANEL)
    const gridRight = () =>
      page.evaluate(
        () =>
          document.querySelector(".split-panes-grid")?.getBoundingClientRect().right ?? 0,
      )
    const panelAttr = async (name: string) => {
      if ((await panel.count()) === 0) return undefined
      return panel.getAttribute(name)
    }

    const before = await gridRight()
    assert.ok(before > 0, "split panes grid has measurable right edge")

    await page.keyboard.press("ControlOrMeta+Alt+KeyB")
    await waitFor(
      () => panelAttr("aria-hidden"),
      (hidden) => hidden === null,
      abort,
      "ControlOrMeta+Alt+KeyB to open the right panel",
    )
    await waitFor(
      gridRight,
      (beside) => beside < before - 100,
      abort,
      "panes grid to make room for the right panel",
    )

    await sendAndExpectReply(
      page,
      agent,
      "message beside open panel",
      "answered beside open panel",
      abort,
    )

    const expandButton = page.getByRole("button", { name: "Expand Panel" })
    await expandButton.click()
    await waitFor(
      () => panelAttr("data-maximized"),
      (value) => value !== null && value !== undefined,
      abort,
      "Expand Panel to maximize the right panel",
    )

    const chatTabCount = await page.evaluate(
      ({ pane, header }) =>
        Array.from(document.querySelectorAll('[role="tablist"], [role="tab"]')).filter(
          (tab) =>
            tab.getClientRects().length > 0 &&
            !tab.closest("[inert], #workspace-panel") &&
            (!tab.closest(pane) || tab.closest(header)),
        ).length,
      { pane: PANE, header: PANE_HEADER },
    )
    assert.equal(chatTabCount, 0, "window draws no tab strip for chats")

    const emptyCount = await panel.locator("[data-panel-empty]").count()
    const tabsCount = await panel.locator(".workspace-panel-tabs").count()
    assert.ok(
      emptyCount > 0 || tabsCount > 0,
      "expanded panel shows its tabs or empty note",
    )
    if (emptyCount > 0) {
      assert.equal((await panel.innerText()).trim(), "Nothing open")
    }
    assert.equal(
      await page
        .locator('.workspace-titlebar [aria-controls="workspace-sidebar"]')
        .count(),
      0,
      "expanded panel titlebar hides the sidebar toggle",
    )

    await page.keyboard.press("ControlOrMeta+KeyN")
    await waitFor(
      () => page.locator(`${PANEL}[data-maximized]`).count(),
      (count) => count === 0,
      abort,
      "ControlOrMeta+KeyN to dock the maximized panel",
    )
    const home = page.locator(`${FOCUSED_PANE} .workspace-pane-home`)
    await home.locator("[data-composer-field]").waitFor()
    const homeInert = await home.evaluate((node) => node.closest("[inert]") !== null)
    assert.equal(homeInert, false, "new session opens visible and not inert")

    const row = chatRow(page, chatId).first()
    await row.click()
    await waitFor(
      () => page.getByText("answered beside open panel").count(),
      (count) => count > 0,
      abort,
      "original chat to reopen",
    )

    await expandButton.click()
    await waitFor(
      () => panelAttr("data-maximized"),
      (value) => value !== null && value !== undefined,
      abort,
      "Expand Panel to maximize the right panel again",
    )
    await page.keyboard.press("Escape")
    await waitFor(
      () => panelAttr("data-maximized"),
      (value) => value === null,
      abort,
      "Escape to restore the maximized panel",
    )

    await page.keyboard.press("ControlOrMeta+Alt+KeyB")
    await waitFor(
      () => panelAttr("aria-hidden"),
      (hidden) => hidden === "true",
      abort,
      "ControlOrMeta+Alt+KeyB to close the right panel",
    )
    await waitFor(
      gridRight,
      (after) => Math.abs(after - before) <= 1,
      abort,
      "panes grid to reclaim width after closing the right panel",
    )

    assert.deepEqual(window.errors(), [])
  },
)
